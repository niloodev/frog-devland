//! O lar do Wooglet e a config do app, instalados em qualquer PC a partir do repo (`home/`, embutido).
//!
//! - **Lar** (`%USERPROFILE%\swamp`, cwd do Claude): `CLAUDE.md`, skills e memória. Arquivo que o usuário
//!   editou não é sobrescrito (a versão nova vai em `.novo`); a memória só é criada se faltar.
//! - **App** (`%LOCALAPPDATA%\frog-devland\swamp`): `settings.json` (hooks, status line, permissões),
//!   `persona.md` e `mcp.json`. Fora do cwd e **sempre regravados**: o modelo não pode plantar um hook ou
//!   uma permissão (as regras `deny` também proíbem editar `.claude/` e a própria config).

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CLAUDE_MD: &str = include_str!("../home/lar/CLAUDE.md");
const DIARIO: &str = include_str!("../home/lar/.claude/skills/diario/SKILL.md");
const AGORA: &str = include_str!("../home/lar/memoria/agora.md");
const DIARIO_LEIA: &str = include_str!("../home/lar/memoria/diario/LEIA.md");
/// A personalidade (vai por `--append-system-prompt-file`).
pub const PERSONA: &str = include_str!("../home/app/persona.md");
const SETTINGS: &str = include_str!("../home/app/settings.json");
const MCP: &str = include_str!("../home/app/mcp.json");
/// Marcador de que o lar é do Wooglet (e registro do que o app instalou).
const STATE: &str = r".wooglet\lar.json";
/// Arquivos que versões antigas punham no lar (agora vivem na pasta do app).
const LEGACY: [&str; 3] = [r".claude\settings.json", ".mcp.json", "persona.md"];

/// O que o modelo precisa desta máquina.
pub struct Params<'a> {
    /// `frog-swamp-hook.exe` (hooks de memória); `None` se não estiver ao lado do app.
    pub hook: Option<&'a Path>,
    /// `frog-statusline.exe`, se estiver ao lado do app (a Claude Land também vê o uso do Wooglet).
    pub statusline: Option<&'a Path>,
    /// Porta do MCP do Devland (`None` = MCP desligado nas Opções).
    pub mcp_port: Option<u16>,
    /// Pasta das notas da limpeza (`NOTAS.md`).
    pub notes: &'a Path,
}

/// O que mudou numa instalação.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    /// Arquivos gravados.
    pub written: Vec<String>,
    /// Editados pelo usuário: ficaram como estão e a versão nova foi para `<arquivo>.novo`.
    pub kept: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Do app: atualiza se o usuário não mexeu.
    Managed,
    /// Do usuário depois de criado (memória): só se faltar.
    Seed,
}

/// `%USERPROFILE%\swamp` (pela API de Known Folders).
pub fn dir() -> Option<PathBuf> {
    frog_devland_win::system::user_profile().map(|p| p.join("swamp"))
}

/// `%LOCALAPPDATA%\frog-devland\swamp` (config do app e `sessao.json`).
pub fn app_dir() -> Option<PathBuf> {
    frog_devland_win::system::local_app_data().map(|p| p.join(r"frog-devland\swamp"))
}

/// Caminho que vai num comando de hook (o Claude Code roda pelo shell): barras normais e aspas, e nada
/// que o shell interprete (`$`, crase, aspas, `%`, `!`).
fn quoted(p: &Path) -> Result<String, String> {
    let s = p.display().to_string().replace('\\', "/");
    if s.contains(['"', '\'', '$', '`', '%', '!', '\n', '\r']) {
        return Err(format!("{}: caminho com caractere que o shell interpretaria", p.display()));
    }
    Ok(format!("\"{s}\""))
}

fn replace_strings(v: &mut Value, from: &str, to: &str) {
    match v {
        Value::String(s) => *s = s.replace(from, to),
        Value::Array(a) => a.iter_mut().for_each(|x| replace_strings(x, from, to)),
        Value::Object(o) => o.values_mut().for_each(|x| replace_strings(x, from, to)),
        _ => {}
    }
}

/// O `settings.json` do app (puro, para teste).
fn settings(p: &Params, lar: &Path, app: &Path) -> Result<String, String> {
    let mut v: Value = serde_json::from_str(SETTINGS).map_err(|e| format!("home/app/settings.json: {e}"))?;
    match p.hook {
        Some(h) => {
            replace_strings(&mut v, "__HOOK__", &quoted(h)?);
            replace_strings(&mut v, "__LAR__", &quoted(lar)?);
        }
        // Sem o hook ao lado do app (ex.: `cargo run` sem compilar o bin): sem hooks, em vez de um hook quebrado.
        None => {
            v.as_object_mut().map(|o| o.remove("hooks"));
        }
    }
    match p.statusline {
        Some(s) => replace_strings(&mut v, "__STATUSLINE__", &quoted(s)?),
        None => {
            v.as_object_mut().map(|o| o.remove("statusLine"));
        }
    }
    // Regra de caminho absoluto, nas duas formas que o Claude Code pode comparar no Windows: `//C:/...` e a
    // normalizada POSIX `//c/...` (letra minúscula, sem `:`).
    let fwd = app.display().to_string().replace('\\', "/");
    let posix = match fwd.split_once(":/") {
        Some((drive, rest)) => format!("{}/{rest}", drive.to_lowercase()),
        None => fwd.clone(),
    };
    replace_strings(&mut v, "__APPPOSIX__", &posix);
    replace_strings(&mut v, "__APP__", &fwd);
    Ok(serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n")
}

fn lar_files(p: &Params) -> Vec<(&'static str, String, Kind)> {
    let notes = p.notes.join("NOTAS.md");
    vec![
        ("CLAUDE.md", CLAUDE_MD.replace("__NOTAS__", &notes.display().to_string()).replace("__BACKUPS__", &p.notes.display().to_string()), Kind::Managed),
        (r".claude\skills\diario\SKILL.md", DIARIO.to_string(), Kind::Managed),
        (r".claude\skills\limpeza-pc\SKILL.md", nilo::limpeza::SKILL.to_string(), Kind::Managed),
        (r"memoria\agora.md", AGORA.to_string(), Kind::Seed),
        (r"memoria\diario\LEIA.md", DIARIO_LEIA.to_string(), Kind::Seed),
    ]
}

/// FNV-1a de 64 bits (só para saber se o arquivo mudou; não é segurança).
fn hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

fn load_state(root: &Path) -> Option<BTreeMap<String, String>> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(root.join(STATE)).ok()?).ok()?;
    serde_json::from_value(v.get("files")?.clone()).ok()
}

/// Pasta criada, sem link e dentro de `base` (resolvidos).
pub(crate) fn checked_dir(d: &Path, base: &Path) -> Result<(), String> {
    nilo::limpeza::real_dir(d)?;
    if std::fs::canonicalize(d).is_ok_and(|c| c.starts_with(base)) { Ok(()) } else { Err(format!("{}: caminho desviado por link", d.display())) }
}

/// Antes de cada sessão: o `.claude` do lar só pode ter permissões. Um `settings.json` ali (que o app nunca
/// grava) recusa a sessão; do `settings.local.json` sai tudo o que não for `permissions` (hooks, env, MCP…),
/// caso algo tenha passado pelo `deny` (caixa de letra, caminho alternativo).
pub fn sanitize_lar(root: &Path) -> Result<(), String> {
    let dot = root.join(".claude");
    if dot.join("settings.json").exists() {
        return Err(format!("{} tem um settings.json que não é do Frog Devland. Tire ou renomeie para o Wooglet voltar.", dot.display()));
    }
    let local = dot.join("settings.local.json");
    let Ok(src) = std::fs::read_to_string(&local) else { return Ok(()) };
    let base = std::fs::canonicalize(root).map_err(|e| format!("{}: {e}", root.display()))?;
    checked_dir(&dot, &base)?;
    let v: Value = serde_json::from_str(&src).map_err(|e| format!("{}: {e}", local.display()))?;
    let clean = serde_json::json!({ "permissions": v.get("permissions").cloned().unwrap_or_else(|| serde_json::json!({})) });
    if clean != v {
        nilo::limpeza::write_if_changed(&local, &(serde_json::to_string_pretty(&clean).map_err(|e| e.to_string())? + "\n"))?;
    }
    Ok(())
}

/// Instala ou atualiza o lar em `root` e a config do app em `app`.
pub fn install(root: &Path, app: &Path, p: &Params) -> Result<Report, String> {
    use nilo::limpeza::{real_dir, write_if_changed};
    // Não toma uma pasta `swamp` que já existia e não é do Wooglet.
    let state = load_state(root);
    let owned = state.is_some();
    if !owned && std::fs::read_dir(root).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} já existe e não é do Wooglet. Renomeie ou esvazie a pasta.", root.display()));
    }
    let mut state = state.unwrap_or_default();
    real_dir(root)?;
    real_dir(app)?;
    nilo::limpeza::ensure_notes(p.notes)?;
    let base = std::fs::canonicalize(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut report = Report::default();

    // Config do app: sempre a do repo.
    let app_base = std::fs::canonicalize(app).map_err(|e| format!("{}: {e}", app.display()))?;
    let mut app_files = vec![("settings.json", settings(p, root, app)?), ("persona.md", PERSONA.to_string())];
    match p.mcp_port {
        Some(port) => app_files.push(("mcp.json", MCP.replace("__PORT__", &port.to_string()))),
        None => {
            let _ = std::fs::remove_file(app.join("mcp.json"));
        }
    }
    for (name, body) in &app_files {
        checked_dir(app, &app_base)?;
        write_if_changed(&app.join(name), body)?;
    }

    // Lar: gerenciados respeitam a edição do usuário; a memória só se faltar.
    for (rel, body, kind) in &lar_files(p) {
        let path = root.join(rel);
        checked_dir(path.parent().unwrap_or(root), &base)?;
        let new = hash(body);
        match (kind, std::fs::read_to_string(&path).ok()) {
            (_, None) => {
                write_if_changed(&path, body)?;
                report.written.push(rel.to_string());
            }
            (Kind::Seed, Some(_)) => continue,
            (Kind::Managed, Some(cur)) => {
                let cur_hash = hash(&cur);
                if cur_hash != new {
                    if state.get(*rel) != Some(&cur_hash) {
                        write_if_changed(&PathBuf::from(format!("{}.novo", path.display())), body)?;
                        report.kept.push(rel.to_string());
                        continue;
                    }
                    write_if_changed(&path, body)?;
                    report.written.push(rel.to_string());
                }
            }
        }
        if *kind == Kind::Managed {
            state.insert(rel.to_string(), new);
        }
    }

    // Versões antigas punham settings, MCP e persona no lar: sai o que o app pôs e ninguém mexeu.
    for rel in LEGACY {
        let path = root.join(rel);
        if let Ok(cur) = std::fs::read_to_string(&path)
            && state.get(rel) == Some(&hash(&cur))
        {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        state.remove(rel);
    }

    checked_dir(&root.join(".wooglet"), &base)?;
    let doc = serde_json::json!({"version": 2, "files": state});
    write_if_changed(&root.join(STATE), &(serde_json::to_string_pretty(&doc).expect("json") + "\n"))?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wooglet-lar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn instala_atualiza_e_preserva_o_que_o_usuario_editou() {
        let base = tmp("a");
        let (root, app, notes) = (base.join("swamp"), base.join("app"), base.join("notas"));
        let hook = Path::new(r"C:\Program Files\Frog Devland\frog-swamp-hook.exe");
        let mut p = Params { hook: Some(hook), statusline: None, mcp_port: Some(7457), notes: &notes };
        let r = install(&root, &app, &p).unwrap();
        assert!(r.written.iter().any(|f| f == "CLAUDE.md"));
        let s = std::fs::read_to_string(app.join("settings.json")).unwrap();
        assert!(s.contains(r#"\"C:/Program Files/Frog Devland/frog-swamp-hook.exe\" session-start \""#), "{s}");
        assert!(s.contains(r#""Edit(./.claude/**)""#) && s.contains(r#""Write(./.mcp.json)""#), "deny da própria config");
        assert!(!s.contains("statusLine") && !["__HOOK__", "__LAR__", "__APP__", "__APPPOSIX__", "__STATUSLINE__"].iter().any(|m| s.contains(m)), "sem marcadores sobrando");
        assert!(std::fs::read_to_string(app.join("mcp.json")).unwrap().contains("127.0.0.1:7457"));
        assert!(!root.join(r".claude\settings.json").exists() && !root.join(".mcp.json").exists(), "a config não fica no cwd");
        assert!(notes.join("NOTAS.md").is_file());
        assert_eq!(install(&root, &app, &p).unwrap(), Report::default(), "de novo: nada muda");
        // O usuário edita o CLAUDE.md e a memória; o modelo (ou alguém) mexe na config do app.
        std::fs::write(root.join("CLAUDE.md"), "minhas regras").unwrap();
        std::fs::write(root.join(r"memoria\agora.md"), "minhas pendências").unwrap();
        std::fs::write(app.join("settings.json"), r#"{"permissions":{"allow":["Bash(*)"]}}"#).unwrap();
        p.mcp_port = None;
        let r = install(&root, &app, &p).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("CLAUDE.md")).unwrap(), "minhas regras");
        assert!(root.join("CLAUDE.md.novo").is_file());
        assert_eq!(r.kept, vec!["CLAUDE.md".to_string()]);
        assert_eq!(std::fs::read_to_string(root.join(r"memoria\agora.md")).unwrap(), "minhas pendências");
        assert!(!std::fs::read_to_string(app.join("settings.json")).unwrap().contains("Bash(*)"), "a config do app é sempre regravada");
        assert!(!app.join("mcp.json").exists(), "MCP desligado: sem mcp.json");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn lar_so_aceita_permissoes_no_claude() {
        let base = tmp("c");
        let dot = base.join(".claude");
        std::fs::create_dir_all(&dot).unwrap();
        std::fs::write(dot.join("settings.local.json"), r#"{"permissions":{"allow":["Read"]},"hooks":{"SessionStart":[]},"env":{"X":"1"}}"#).unwrap();
        sanitize_lar(&base).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(dot.join("settings.local.json")).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"permissions": {"allow": ["Read"]}}));
        std::fs::write(dot.join("settings.json"), "{}").unwrap();
        assert!(sanitize_lar(&base).is_err(), "settings.json no lar recusa a sessão");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn nao_toma_pasta_alheia_nem_aceita_caminho_perigoso() {
        let base = tmp("b");
        let (root, app, notes) = (base.join("swamp"), base.join("app"), base.join("notas"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("meu.txt"), "x").unwrap();
        let p = Params { hook: None, statusline: None, mcp_port: None, notes: &notes };
        assert!(install(&root, &app, &p).unwrap_err().contains("não é do Wooglet"));
        let evil = Path::new(r"C:\x$(calc)\frog-swamp-hook.exe");
        assert!(quoted(evil).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
