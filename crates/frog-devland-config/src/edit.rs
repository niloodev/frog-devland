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
    /// Config da 0.7.x (v1) para a v2 (`[dev]`, nomes novos dos módulos, `version`, `setup`).
    MigrateV2,
    /// `[[island]]` de `id`: `monitor = "…"`.
    IslandMonitor(String, &'static str),
    /// `[dev]` (ou `[nilo]` numa config não migrada): chave de texto.
    NiloText(&'static str, String),
    /// `[dev]` (ou `[nilo]` numa config não migrada): chave booleana.
    NiloBool(&'static str, bool),
    /// `updates` e `auto_update`.
    Updates(crate::UpdateMode),
    /// `[mcp] enabled`.
    McpEnabled(bool),
    /// `theme.toml`: chave de texto na raiz (`mode`, `backdrop`).
    Theme(&'static str, &'static str),
    /// O assistente de configuração (`SetupPlan`).
    Setup(Box<SetupPlan>),
}

/// Uma ilha do assistente: `(id, module no arquivo, área, monitor)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IslandSpec {
    /// Id da ilha.
    pub id: String,
    /// `module` como vai no arquivo (`dev`, `tasks`, `agents`, `swamp`).
    pub module: String,
    /// `[col, linha, largura, altura]`.
    pub area: [u8; 4],
    /// `primary` | `secondary` | `all`.
    pub monitor: String,
}

/// O que o assistente de configuração grava de uma vez (validado junto no `apply`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SetupPlan {
    /// `language`.
    pub language: Option<String>,
    /// Chaves de texto da `[dev]` (`distro`, `wsl`, `docker`, `terminal`, `projects`, `projects_wsl`…).
    pub dev: Vec<(String, String)>,
    /// Troca todas as `[[island]]` (só quando o conjunto de ilhas mudou).
    pub islands: Option<Vec<IslandSpec>>,
    /// `[mcp] token`.
    pub mcp_token: Option<String>,
    /// `setup` (versão do assistente concluída).
    pub setup: Option<u32>,
    /// `updates` e `auto_update`.
    pub updates: Option<crate::UpdateMode>,
}

/// Aplica `c` em `config.toml`/`theme.toml` de `dir`. Erro = nada gravado (mensagem para a UI). Arquivo que é
/// link simbólico (dotfiles) é recusado: gravar trocaria o link por um arquivo (a migração também pula link).
pub fn apply(dir: &Path, c: &Change) -> Result<(), String> {
    // Uma gravação por vez (Opções, bordas e modo layout podem disparar juntos): sem intercalar ler/escrever.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (cfg_path, theme_path) = (dir.join("config.toml"), dir.join("theme.toml"));
    let cfg = crate::read_capped(&cfg_path)?;
    let theme = crate::read_capped(&theme_path)?;
    let (new_cfg, new_theme) = edit(&cfg, &theme, c)?;
    crate::parse(&new_cfg, &new_theme).map_err(|e| e.join(" | "))?;
    // Antes de gravar qualquer um: um link no meio não deixa a mudança pela metade.
    for (p, changed) in [(&cfg_path, new_cfg != cfg), (&theme_path, new_theme != theme)] {
        if changed && std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return Err(format!("{name} é um link simbólico: edite o arquivo de destino à mão (gravar daqui trocaria o link por um arquivo)"));
        }
    }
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
        Change::MigrateV2 => migrate_v2(&mut doc),
        Change::IslandMonitor(id, m) => {
            keep_comment(&mut island(&mut doc, id)?["monitor"], Value::from(*m));
        }
        Change::NiloText(k, v) => {
            let dev = dev_table(&doc);
            keep_comment(table(&mut doc, dev).entry(k).or_insert(Item::None), Value::from(v.as_str()))
        }
        Change::NiloBool(k, v) => {
            let dev = dev_table(&doc);
            keep_comment(table(&mut doc, dev).entry(k).or_insert(Item::None), Value::from(*v))
        }
        Change::McpEnabled(v) => keep_comment(table(&mut doc, "mcp").entry("enabled").or_insert(Item::None), Value::from(*v)),
        Change::Updates(m) => updates(&mut doc, *m),
        Change::Theme(k, v) => keep_comment(&mut tdoc[*k], Value::from(*v)),
        Change::Setup(p) => setup(&mut doc, p),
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

/// Config da 0.7.x (v1) para a v2: `[nilo]` vira `[dev]` (na mesma posição), `module = "nilo"`/`"claude"`
/// viram `"dev"`/`"agents"`, `version = 2` e `setup = 1` (quem já usa não é jogado no assistente). Tudo o
/// mais (valores, comentários, ordem) fica. Idempotente.
fn migrate_v2(doc: &mut DocumentMut) {
    // Com `[dev]` já presente, o `[nilo]` fica onde está (o load avisa que ele é ignorado): nada se perde.
    if !doc.contains_key("dev")
        && let Some(mut item) = doc.remove("nilo")
    {
        if let Some(t) = item.as_table_mut() {
            t.set_implicit(false);
        }
        doc.insert("dev", item);
    }
    if let Some(arr) = doc.get_mut("island").and_then(Item::as_array_of_tables_mut) {
        for t in arr.iter_mut() {
            let key = t.get("module").and_then(Item::as_str).map(|m| crate::module_key(m).to_owned());
            if let Some(k) = key.filter(|k| t.get("module").and_then(Item::as_str) != Some(k.as_str())) {
                keep_comment(&mut t["module"], Value::from(k));
            }
        }
    }
    keep_comment(doc.entry("version").or_insert(Item::None), Value::from(i64::from(crate::CONFIG_VERSION)));
    if !doc.contains_key("setup") {
        doc["setup"] = value(1);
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

fn updates(doc: &mut DocumentMut, m: crate::UpdateMode) {
    use crate::UpdateMode::{Auto, Off};
    for (k, on) in [("updates", m != Off), ("auto_update", m == Auto)] {
        keep_comment(doc.entry(k).or_insert(Item::None), Value::from(on));
    }
}

/// Aplica o plano do assistente: chaves da raiz, da `[dev]` (ou `[nilo]` não migrada), do `[mcp]` e,
/// se pedido, troca as `[[island]]` (comentários das chaves tocadas ficam).
fn setup(doc: &mut DocumentMut, p: &SetupPlan) {
    if let Some(l) = &p.language {
        keep_comment(doc.entry("language").or_insert(Item::None), Value::from(l.as_str()));
    }
    if let Some(s) = p.setup {
        keep_comment(doc.entry("setup").or_insert(Item::None), Value::from(i64::from(s)));
    }
    if let Some(u) = p.updates {
        updates(doc, u);
    }
    let dev = dev_table(doc);
    for (k, v) in &p.dev {
        keep_comment(table(doc, dev).entry(k).or_insert(Item::None), Value::from(v.as_str()));
    }
    if let Some(t) = &p.mcp_token {
        keep_comment(table(doc, "mcp").entry("token").or_insert(Item::None), Value::from(t.as_str()));
    }
    if let Some(islands) = &p.islands {
        let mut a = toml_edit::ArrayOfTables::new();
        for s in islands {
            let mut t = toml_edit::Table::new();
            t["id"] = value(s.id.as_str());
            let mut arr = toml_edit::Array::new();
            for v in s.area {
                arr.push(i64::from(v));
            }
            t["area"] = value(arr);
            t["monitor"] = value(s.monitor.as_str());
            t["module"] = value(s.module.as_str());
            a.push(t);
        }
        doc.insert("island", Item::ArrayOfTables(a));
    }
}

/// Tabela da ilha Dev no arquivo: `[dev]` (v2) ou, numa config ainda não migrada, `[nilo]`.
fn dev_table(doc: &DocumentMut) -> &'static str {
    if doc.contains_table("nilo") && !doc.contains_table("dev") { "nilo" } else { "dev" }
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

    /// A config real de um usuário da 0.7.2 (nomes trocados): tudo continua igual depois da migração.
    const USER_V1: &str = "[[island]]\nid = \"dev\"\nmonitor = \"secondary\"\nmodule = \"nilo\"\narea = [0, 0, 4, 3]\n\n[[island]]\nid = \"tasks\"\narea = [4, 0, 8, 3]\nmonitor = \"secondary\"\nmodule = \"tasks\"\n\n[nilo]\ndistro = \"Ubuntu\"                     # distro do WSL\nterminal_profile = \"Ubuntu\"\nmsys_profile = \"MSYS / MSYS2\"\nprojects = 'C:\\Users\\eu\\projects'  # pasta de projetos no Windows\nprojects_wsl = \"/home/eu/projects-wsl\"\nandroid_sdk = ''\n\n[[island]]\nid = \"claude\"\narea = [0, 3, 4, 5]\nmonitor = \"secondary\"\nmodule = \"claude\"\n\n[[island]]\nid = \"swamp\"\narea = [4, 3, 4, 5]\nmonitor = \"secondary\"\nmodule = \"swamp\"\n";

    #[test]
    fn migrate_v2_keeps_everything() {
        let before = crate::parse(USER_V1, THEME).unwrap().config;
        let (c, _) = edit(USER_V1, THEME, &Change::MigrateV2).unwrap();
        let after = crate::parse(&c, THEME).unwrap();
        assert!(after.warnings.is_empty(), "{:?}", after.warnings);
        let a = &after.config;
        assert_eq!((a.version, a.setup), (2, 1), "quem já usa não cai no assistente");
        assert_eq!(a.islands, before.islands, "ilhas iguais (módulos internos iguais)");
        assert_eq!(a.nilo, before.nilo, "valores da Dev iguais");
        assert!(c.contains("[dev]") && !c.contains("[nilo]") && c.contains("module = \"agents\"") && c.contains("module = \"dev\""), "{c}");
        assert!(c.contains("# distro do WSL") && c.contains("# pasta de projetos no Windows"), "comentários mantidos: {c}");
        let (again, _) = edit(&c, THEME, &Change::MigrateV2).unwrap();
        assert_eq!(again, c, "idempotente");
        // Opções gravam na tabela que existir.
        let (d, _) = edit(&c, THEME, &Change::NiloText("distro", "Debian".into())).unwrap();
        assert!(d.contains("distro = \"Debian\"") && !d.contains("[nilo]"), "{d}");
    }

    #[test]
    fn update_modes_round_trip() {
        use crate::UpdateMode::{Auto, Notify, Off};
        // Config da 1.2 (sem `auto_update`): `updates = true` continua só avisando.
        let mut c = "version = 2\nupdates = true # meu\n[dev]\ndistro = \"X\"\n".to_owned();
        assert_eq!(crate::parse(&c, THEME).unwrap().config.update_mode(), Notify);
        for m in [Auto, Off, Notify] {
            c = edit(&c, THEME, &Change::Updates(m)).unwrap().0;
            let l = crate::parse(&c, THEME).unwrap();
            assert_eq!((l.config.update_mode(), l.config.nilo.distro.as_str(), l.warnings.len()), (m, "X", 0), "{c}");
        }
        assert!(c.contains("# meu"));
    }

    #[test]
    fn setup_plan_writes_everything_at_once() {
        let plan = SetupPlan {
            language: Some("en".into()),
            dev: vec![("wsl".into(), "off".into()), ("docker".into(), "windows".into())],
            islands: Some(vec![
                IslandSpec { id: "dev".into(), module: "dev".into(), area: [9, 0, 3, 8], monitor: "primary".into() },
                IslandSpec { id: "agents".into(), module: "agents".into(), area: [0, 0, 9, 8], monitor: "primary".into() },
            ]),
            mcp_token: Some("abcdefghijklmnop".into()),
            setup: Some(1),
            updates: Some(crate::UpdateMode::Auto),
        };
        let (c, _) = edit(crate::DEFAULT_CONFIG, THEME, &Change::Setup(Box::new(plan))).unwrap();
        let l = crate::parse(&c, THEME).unwrap();
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
        let k = &l.config;
        assert_eq!((k.language.as_str(), k.setup, k.nilo.wsl.as_str(), k.nilo.docker.as_str(), k.mcp.token.as_str()), ("en", 1, "off", "windows", "abcdefghijklmnop"));
        assert_eq!(k.update_mode(), crate::UpdateMode::Auto);
        assert_eq!(k.islands.iter().map(|i| i.module.as_str()).collect::<Vec<_>>(), ["nilo", "claude"]);
        assert!(c.contains("# auto (o idioma do Windows)"), "comentário da chave fica: {c}");
    }

    #[test]
    fn link_simbolico_e_recusado() {
        let dir = std::env::temp_dir().join(format!("devland-edit-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("real.toml"), crate::DEFAULT_CONFIG).unwrap();
        std::fs::write(dir.join("theme.toml"), THEME).unwrap();
        // Criar link pede o modo de desenvolvedor (ou admin) no Windows: sem ele, não há o que testar.
        if std::os::windows::fs::symlink_file(dir.join("real.toml"), dir.join("config.toml")).is_ok() {
            let e = apply(&dir, &Change::NiloBool("notify", false)).unwrap_err();
            assert!(e.contains("link simbólico"), "{e}");
            assert!(std::fs::symlink_metadata(dir.join("config.toml")).unwrap().file_type().is_symlink(), "o link fica");
            assert_eq!(std::fs::read_to_string(dir.join("real.toml")).unwrap(), crate::DEFAULT_CONFIG, "nada gravado");
        }
        let _ = std::fs::remove_dir_all(&dir);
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
