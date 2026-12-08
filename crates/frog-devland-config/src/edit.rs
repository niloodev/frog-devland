//! Edição da config pelo menu de Opções: altera um campo com `toml_edit` (comentários e ordem
//! preservados), valida o par config+tema inteiro e só então grava (arquivo temporário + rename).
//! O watcher recarrega em seguida, como numa edição à mão. Bloqueia: chamar fora da UI.
use std::path::Path;
use toml_edit::{DocumentMut, Item, Value, value};

/// O que mudar.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// `[[island]]` de `id`: `size = [w, h]`.
    IslandSize(String, [u32; 2]),
    /// `[[island]]` de `id`: `monitor = "…"`.
    IslandMonitor(String, &'static str),
    /// `[[island]]` de `id`: `anchor = "…"` (canto/posição).
    IslandAnchor(String, &'static str),
    /// `[nilo]`: chave de texto.
    NiloText(&'static str, String),
    /// `[nilo]`: chave booleana.
    NiloBool(&'static str, bool),
    /// `theme.toml`: chave de texto na raiz (`mode`, `backdrop`).
    Theme(&'static str, &'static str),
}

/// Aplica `c` em `config.toml`/`theme.toml` de `dir`. Erro = nada gravado (mensagem para a UI).
pub fn apply(dir: &Path, c: &Change) -> Result<(), String> {
    // Uma gravação por vez (Opções e largura podem disparar juntas): sem intercalar ler/escrever.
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
        Change::IslandSize(id, [w, h]) => {
            let mut arr = toml_edit::Array::new();
            arr.push(i64::from(*w));
            arr.push(i64::from(*h));
            island(&mut doc, id)?["size"] = value(arr);
        }
        Change::IslandMonitor(id, m) => {
            keep_comment(&mut island(&mut doc, id)?["monitor"], Value::from(*m));
        }
        Change::IslandAnchor(id, a) => {
            keep_comment(&mut island(&mut doc, id)?["anchor"], Value::from(*a));
        }
        Change::NiloText(k, v) => keep_comment(table(&mut doc, "nilo").entry(k).or_insert(Item::None), Value::from(v.as_str())),
        Change::NiloBool(k, v) => keep_comment(table(&mut doc, "nilo").entry(k).or_insert(Item::None), Value::from(*v)),
        Change::Theme(k, v) => keep_comment(&mut tdoc[*k], Value::from(*v)),
    }
    Ok((doc.to_string(), tdoc.to_string()))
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
        let (c, _) = edit(CFG, THEME, &Change::IslandAnchor("dev".into(), "bottom-left")).unwrap();
        assert!(c.contains("anchor = \"bottom-left\""), "cria a chave se faltar");
        crate::parse(&c, THEME).unwrap();
        let (c, _) = edit(CFG, THEME, &Change::NiloText("distro", "Debian".into())).unwrap();
        assert!(c.contains("distro = \"Debian\" # nome"));
        let (c, _) = edit(CFG, THEME, &Change::IslandSize("dev".into(), [480, 640])).unwrap();
        assert!(c.contains("size = [480, 640]"));
        let (c, _) = edit(CFG, THEME, &Change::NiloBool("notify", false)).unwrap();
        assert!(c.contains("notify = false"));
        let (_, t) = edit(CFG, THEME, &Change::Theme("mode", "dark")).unwrap();
        assert!(t.contains("mode = \"dark\""));
        assert!(edit(CFG, THEME, &Change::IslandSize("x".into(), [1, 1])).is_err());
    }
}
