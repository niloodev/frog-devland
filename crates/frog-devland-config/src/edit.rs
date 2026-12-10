//! Edição da config pelo menu de Opções: altera um campo com `toml_edit` (comentários e ordem
//! preservados), valida o par config+tema inteiro e só então grava (arquivo temporário + rename).
//! O watcher recarrega em seguida, como numa edição à mão. Bloqueia: chamar fora da UI.
use std::path::Path;
use toml_edit::{DocumentMut, Item, Value, value};

/// O que mudar.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// `[[island]]` de `id`: `area = [col, linha, largura, altura]`.
    IslandArea(String, [u8; 4]),
    /// Várias áreas de uma vez (modo layout: trocar duas ilhas de lugar só valida no fim).
    Areas(Vec<(String, [u8; 4])>),
    /// Config de antes da grade: `anchor`/`offset`/`size` viram `area`; ganha a ilha de tarefas se couber.
    Migrate,
    /// `[[island]]` de `id`: `monitor = "…"`.
    IslandMonitor(String, &'static str),
    /// `[nilo]`: chave de texto.
    NiloText(&'static str, String),
    /// `[nilo]`: chave booleana.
    NiloBool(&'static str, bool),
    /// `[mcp] enabled`.
    McpEnabled(bool),
    /// `theme.toml`: chave de texto na raiz (`mode`, `backdrop`).
    Theme(&'static str, &'static str),
}

/// Aplica `c` em `config.toml`/`theme.toml` de `dir`. Erro = nada gravado (mensagem para a UI).
pub fn apply(dir: &Path, c: &Change) -> Result<(), String> {
    // Uma gravação por vez (Opções, bordas e modo layout podem disparar juntos): sem intercalar ler/escrever.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (cfg_path, theme_path) = (dir.join("config.toml"), dir.join("theme.toml"));
    let cfg = crate::read_capped(&cfg_path)?;
    let theme = crate::read_capped(&theme_path)?;
    let (new_cfg, new_theme) = edit(&cfg, &theme, c)?;
    crate::parse(&new_cfg, &new_theme).map_err(|e| e.join(" | "))?;
    if new_cfg != cfg {
        write_atomic(&cfg_path, &new_cfg)?;
    }
    if new_theme != theme {
        write_atomic(&theme_path, &new_theme)?;
    }
    Ok(())
}

/// Aplica a mudança aos textos. Puro.
pub fn edit(cfg: &str, theme: &str, c: &Change) -> Result<(String, String), String> {
    let mut doc: DocumentMut = cfg.parse().map_err(|e| format!("config.toml: {e}"))?;
    let mut tdoc: DocumentMut = theme.parse().map_err(|e| format!("theme.toml: {e}"))?;
    match c {
        Change::IslandArea(id, a) => set_area(island(&mut doc, id)?, *a),
        Change::Areas(v) => {
            for (id, a) in v {
                set_area(island(&mut doc, id)?, *a);
            }
        }
        Change::Migrate => migrate(&mut doc, cfg)?,
        Change::IslandMonitor(id, m) => {
            keep_comment(&mut island(&mut doc, id)?["monitor"], Value::from(*m));
        }
        Change::NiloText(k, v) => keep_comment(table(&mut doc, "nilo").entry(k).or_insert(Item::None), Value::from(v.as_str())),
        Change::NiloBool(k, v) => keep_comment(table(&mut doc, "nilo").entry(k).or_insert(Item::None), Value::from(*v)),
        Change::McpEnabled(v) => keep_comment(table(&mut doc, "mcp").entry("enabled").or_insert(Item::None), Value::from(*v)),
        Change::Theme(k, v) => keep_comment(&mut tdoc[*k], Value::from(*v)),
    }
    Ok((doc.to_string(), tdoc.to_string()))
}

/// Grava `area` (com o comentário que houver) e tira as chaves antigas da posição.
fn set_area(t: &mut toml_edit::Table, a: [u8; 4]) {
    let mut arr = toml_edit::Array::new();
    for v in a {
        arr.push(i64::from(v));
    }
    keep_comment(t.entry("area").or_insert(Item::None), Value::Array(arr));
    for k in ["anchor", "offset", "size"] {
        t.remove(k);
    }
}

/// Área padrão da ilha de tarefas criada pela migração.
const TASKS_AREA: [u8; 4] = [0, 0, 9, 8];
const DEV_AREA: [u8; 4] = [9, 0, 3, 8];

fn migrate(doc: &mut DocumentMut, cfg: &str) -> Result<(), String> {
    let parsed: crate::Config = toml::from_str(cfg).map_err(|e| format!("config.toml: {e}"))?;
    let add_tasks = !parsed.islands.iter().any(|s| s.module == "tasks" || s.id == "tasks");
    // A Task Land vai para o monitor da 1ª ilha visível (a Dev), não sempre para o principal.
    let host = parsed.islands.iter().find(|s| s.visible && s.monitor != crate::MonitorSel::All).map_or(crate::MonitorSel::Primary, |s| s.monitor);
    // Ilhas antigas viram colunas de altura toda: as que colidiriam com as já postas encolhem (`grid::fit`).
    // Ao criar a Task Land, a 1ª ilha antiga do mesmo monitor vai para o padrão (Dev nas 3 colunas da direita).
    let mut placed: Vec<&crate::Island> = parsed.islands.iter().filter(|s| !s.legacy()).collect();
    let mut areas: Vec<(String, crate::Cells)> = Vec::new();
    let mut moved = false;
    for s in parsed.islands.iter().filter(|s| s.legacy()) {
        let others: Vec<crate::Cells> = placed.iter().filter(|o| s.visible && o.visible && s.shares_monitor(o)).map(|o| areas.iter().find(|(id, _)| *id == o.id).map_or_else(|| o.cells(), |(_, c)| *c)).collect();
        let want = if add_tasks && !moved && s.visible && s.monitor == host {
            moved = true;
            crate::Cells::from_arr(DEV_AREA)
        } else {
            s.cells()
        };
        let c = crate::grid::fit(want, &others).unwrap_or(want);
        set_area(island(doc, &s.id)?, c.arr());
        areas.push((s.id.clone(), c));
        placed.push(s);
    }
    if !add_tasks {
        return Ok(());
    }
    // No monitor da Dev, nas células padrão ou no maior espaço livre que sobrar.
    let same = |m: crate::MonitorSel| !matches!((m, host), (crate::MonitorSel::Primary, crate::MonitorSel::Secondary) | (crate::MonitorSel::Secondary, crate::MonitorSel::Primary));
    let others: Vec<crate::Cells> = parsed.islands.iter().filter(|s| s.visible && same(s.monitor)).map(|s| areas.iter().find(|(id, _)| *id == s.id).map_or_else(|| s.cells(), |(_, c)| *c)).collect();
    let area = crate::grid::fit(crate::Cells::from_arr(TASKS_AREA), &others).or_else(|| crate::grid::fit(crate::Cells { x: 0, y: 0, w: crate::grid::COLS, h: crate::grid::ROWS }, &others));
    if let Some(area) = area {
        let mut t = toml_edit::Table::new();
        t["id"] = value("tasks");
        let mut arr = toml_edit::Array::new();
        for v in area.arr() {
            arr.push(i64::from(v));
        }
        t["area"] = value(arr);
        t["monitor"] = value(host.key());
        t["module"] = value("tasks");
        match doc.get_mut("island").and_then(Item::as_array_of_tables_mut) {
            Some(a) => a.push(t),
            None => {
                let mut a = toml_edit::ArrayOfTables::new();
                a.push(t);
                doc.insert("island", Item::ArrayOfTables(a));
            }
        }
    }
    Ok(())
}

/// Troca o valor mantendo o comentário da linha (decoração), se houver.
fn keep_comment(item: &mut Item, mut v: Value) {
    if let Some(old) = item.as_value() {
        *v.decor_mut() = old.decor().clone();
    }
    *item = Item::Value(v);
}

fn table<'a>(doc: &'a mut DocumentMut, name: &str) -> &'a mut toml_edit::Table {
    if !doc.contains_table(name) {
        doc[name] = toml_edit::table();
    }
    doc[name].as_table_mut().expect("acabou de ser criada como tabela")
}

fn island<'a>(doc: &'a mut DocumentMut, id: &str) -> Result<&'a mut toml_edit::Table, String> {
    doc.get_mut("island")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| a.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
        .ok_or_else(|| format!("ilha '{id}' não encontrada"))
}

fn write_atomic(p: &Path, body: &str) -> Result<(), String> {
    let tmp = p.with_extension(format!("toml.{}.tmp", std::process::id()));
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: &str = "# topo\n[[island]]\nid = \"dev\"\nsize = [400, 640]\nmonitor = \"primary\" # onde\nmodule = \"nilo\"\n\n[nilo]\ndistro = \"Ubuntu\" # nome\n";
    const THEME: &str = "mode = \"system\"\n";

    #[test]
    fn edits_keep_comments() {
        let (c, _) = edit(CFG, THEME, &Change::IslandMonitor("dev".into(), "secondary")).unwrap();
        assert!(c.contains("monitor = \"secondary\" # onde") && c.starts_with("# topo"));
        let (c, _) = edit(CFG, THEME, &Change::NiloText("distro", "Debian".into())).unwrap();
        assert!(c.contains("distro = \"Debian\" # nome"));
        let (c, _) = edit(CFG, THEME, &Change::IslandArea("dev".into(), [9, 0, 3, 8])).unwrap();
        assert!(c.contains("area = [9, 0, 3, 8]") && !c.contains("size"), "{c}");
        crate::parse(&c, THEME).unwrap();
        let (c, _) = edit(CFG, THEME, &Change::NiloBool("notify", false)).unwrap();
        assert!(c.contains("notify = false"));
        let (_, t) = edit(CFG, THEME, &Change::Theme("mode", "dark")).unwrap();
        assert!(t.contains("mode = \"dark\""));
        assert!(edit(CFG, THEME, &Change::IslandArea("x".into(), [0, 0, 1, 1])).is_err());
    }

    #[test]
    fn migrate_adds_area_and_tasks() {
        let (c, _) = edit(CFG, THEME, &Change::Migrate).unwrap();
        let l = crate::parse(&c, THEME).unwrap();
        assert!(!l.config.needs_migration(), "{c}");
        assert_eq!(l.config.islands[0].area, Some([9, 0, 3, 8]));
        assert!(l.config.islands.iter().any(|s| s.module == "tasks" && s.area == Some(TASKS_AREA)));
        let (s, _) = edit(&CFG.replace("\"primary\" # onde", "\"secondary\""), THEME, &Change::Migrate).unwrap();
        let l = crate::parse(&s, THEME).unwrap();
        assert!(l.config.islands.iter().all(|i| i.monitor == crate::MonitorSel::Secondary), "mesmo monitor da Dev: {s}");
        let (again, _) = edit(&c, THEME, &Change::Migrate).unwrap();
        assert_eq!(crate::parse(&again, THEME).unwrap().config.islands.len(), 2, "não duplica");
    }
}
