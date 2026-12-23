//! O lar do Wooglet e a config do app, instalados em qualquer PC a partir do repo (`home/`, embutido).
//!
//! - **Lar** (`frog_devland_win::app::swamp_home`, cwd do Claude): `CLAUDE.md`, skills e memória. Arquivo que o usuário
//!   editou não é sobrescrito (a versão nova vai em `.novo`); a memória só é criada se faltar.
//! - **App** (`%LOCALAPPDATA%\<app>\swamp`): `settings.json` (hooks, status line, permissões),
//!   `persona.md` e `mcp.json`. Fora do cwd e **sempre regravados**: o modelo não pode plantar um hook ou
//!   uma permissão (as regras `deny` também proíbem editar `.claude/` e a própria config).

use frog_devland_i18n::{Lang, fmt, for_model, t};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// (português, inglês) de cada texto do lar.
const CLAUDE_MD: [&str; 2] = [include_str!("../home/lar/CLAUDE.md"), include_str!("../home/lar/CLAUDE.en.md")];
const DIARIO: [&str; 2] = [include_str!("../home/lar/.claude/skills/diario/SKILL.md"), include_str!("../home/lar/.claude/skills/diario/SKILL.en.md")];
const AGORA: [&str; 2] = [include_str!("../home/lar/memoria/agora.md"), include_str!("../home/lar/memoria/agora.en.md")];
const DIARIO_LEIA: [&str; 2] = [include_str!("../home/lar/memoria/diario/LEIA.md"), include_str!("../home/lar/memoria/diario/LEIA.en.md")];
/// A personalidade (vai por `--append-system-prompt-file`).
const PERSONA: [&str; 2] = [include_str!("../home/app/persona.md"), include_str!("../home/app/persona.en.md")];
const SETTINGS: &str = include_str!("../home/app/settings.json");
const MCP: &str = include_str!("../home/app/mcp.json");
/// Marcador de que o lar é do Wooglet (e registro do que o app instalou).
const STATE: &str = frog_devland_win::app::SWAMP_MARKER;
/// Arquivos que versões antigas punham no lar (agora vivem na pasta do app).
const LEGACY: [&str; 3] = [r".claude\settings.json", ".mcp.json", "persona.md"];

/// O que o modelo precisa desta máquina.
pub struct Params<'a> {
    /// Idioma do que vai ao modelo (vale na próxima sessão).
    pub lang: Lang,
    /// `frog-swamp-hook.exe` (hooks de memória); `None` se não estiver ao lado do app.
    pub hook: Option<&'a Path>,
    /// `frog-statusline.exe`, se estiver ao lado do app (a Claude Land também vê o uso do Wooglet).
    pub statusline: Option<&'a Path>,
    /// Porta do MCP do Devland (`None` = MCP desligado nas Opções).
    pub mcp_port: Option<u16>,
    /// Token do MCP (`[mcp] token`; vazio = sem `Authorization`).
    pub mcp_token: &'a str,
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

/// O lar: `%USERPROFILE%\swamp` se já for do Wooglet (instância padrão), senão
/// `%USERPROFILE%\.<app>\swamp` (pela API de Known Folders; ver `frog_devland_win::app::swamp_home`).
pub fn dir() -> Option<PathBuf> {
    frog_devland_win::app::swamp_home()
}

/// O lar que vale: o de `[swamp] home` (só dentro da pasta do usuário, nunca ela mesma: o lar vira cwd de um
/// agente com hooks e regras próprias) ou, vazio, o padrão ([`dir`]). Fora da instância padrão, sempre o lar
/// da instância (`dev`/`measure` nunca dividem o lar da instalada).
pub fn effective_dir(cfg_home: &str) -> Option<PathBuf> {
    if cfg_home.trim().is_empty() || !frog_devland_win::app::is_default() {
        return dir();
    }
    let profile = frog_devland_win::system::user_profile()?;
    chosen_ok(std::path::Path::new(cfg_home), profile).then(|| PathBuf::from(cfg_home))
}

/// Puro: o lar escolhido fica dentro do perfil (não é o próprio perfil) e sem `..`.
fn chosen_ok(p: &std::path::Path, profile: &std::path::Path) -> bool {
    let lower = |x: &std::path::Path| x.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').to_owned();
    let (p_s, prof) = (lower(p), lower(profile));
    !p_s.split('\\').any(|c| c == "..") && p_s.starts_with(&format!("{prof}\\")) && p_s.len() > prof.len() + 1
}

/// `%LOCALAPPDATA%\<app>\swamp` (config do app e `sessao.json`).
pub fn app_dir() -> Option<PathBuf> {
    frog_devland_win::app::local_dir().map(|p| p.join("swamp"))
}

/// Caminho que vai num comando de hook (o Claude Code roda pelo shell): barras normais e aspas, e nada
/// que o shell interprete (`$`, crase, aspas, `%`, `!`).
fn quoted(p: &Path) -> Result<String, String> {
    let s = p.display().to_string().replace('\\', "/");
    if s.contains(['"', '\'', '$', '`', '%', '!', '\n', '\r']) {
        return Err(fmt(t!("{}: caminho com caractere que o shell interpretaria", "{}: path with a character the shell would interpret"), &[&p.display()]));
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
    // O servidor do `mcp.json` tem o nome da instância: as regras de leitura liberadas seguem o mesmo nome.
    replace_strings(&mut v, "mcp__frog-devland__", &format!("mcp__{}__", frog_devland_win::app::app_name()));
    match p.hook {
        Some(h) => {
            // Em português o comando é o de sempre; em inglês o idioma vai no fim.
            if p.lang == Lang::En {
                replace_strings(&mut v, "session-start __LAR__", "session-start __LAR__ en");
                replace_strings(&mut v, "__HOOK__ pre-compact", "__HOOK__ pre-compact en");
            }
            replace_strings(&mut v, "__HOOK__", &quoted(h)?);
            replace_strings(&mut v, "__LAR__", &quoted(lar)?);
        }
        // Sem o hook ao lado do app (ex.: `cargo run` sem compilar o bin): sem hooks, em vez de um hook quebrado.
        None => {
            v.as_object_mut().map(|o| o.remove("hooks"));
        }
    }
    match p.statusline {
        Some(s) => {
            // Instância de teste: a status line grava na pasta dela (`--instance`).
            let inst = frog_devland_win::app::instance_suffix();
            replace_strings(&mut v, "__STATUSLINE__", &format!("{}{inst}", quoted(s)?));
        }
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
    let text = |x: [&'static str; 2]| for_model(p.lang, x[0], x[1]);
    vec![
        ("CLAUDE.md", text(CLAUDE_MD).replace("__NOTAS__", &notes.display().to_string()).replace("__BACKUPS__", &p.notes.display().to_string()), Kind::Managed),
        (r".claude\skills\diario\SKILL.md", text(DIARIO).to_string(), Kind::Managed),
        (r".claude\skills\limpeza-pc\SKILL.md", nilo::limpeza::skill(p.lang).to_string(), Kind::Managed),
        (r"memoria\agora.md", text(AGORA).to_string(), Kind::Seed),
        (r"memoria\diario\LEIA.md", text(DIARIO_LEIA).to_string(), Kind::Seed),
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
    if std::fs::canonicalize(d).is_ok_and(|c| c.starts_with(base)) { Ok(()) } else { Err(fmt(t!("{}: caminho desviado por link", "{}: path redirected by a link"), &[&d.display()])) }
}

/// Pasta dos transcripts do lar no Claude Code: `~\.claude\projects\<lar>`, com cada caractere não alfanumérico do
/// caminho trocado por `-`.
pub fn transcripts_dir(lar: &Path) -> Option<PathBuf> {
    // Como o Claude Code (JS): cada unidade UTF-16 que não é alfanumérica ASCII vira `-` (emoji = dois).
    let name: String = lar.display().to_string().encode_utf16().map(|u| char::from_u32(u32::from(u)).filter(char::is_ascii_alphanumeric).unwrap_or('-')).collect();
    frog_devland_win::system::user_profile().map(|p| p.join(".claude").join("projects").join(name))
}

/// As conversas do Wooglet são efêmeras: a memória fica no diário e no `agora.md`. Apaga os transcripts do lar
/// de dias anteriores (`*.jsonl` e a pasta de cada sessão), sem seguir link; a `memory/` do Claude Code e as
/// conversas de hoje ficam. `day_of` dá o dia local de um instante. Devolve quantos itens saíram.
pub fn prune_transcripts(dir: &Path, lar: &Path, today: (u16, u8, u8), day_of: impl Fn(std::time::SystemTime) -> Option<(u16, u8, u8)>) -> usize {
    // A própria pasta como link: não segue (apagaria no destino).
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut gone = 0;
    for e in entries.flatten() {
        let path = e.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let session_dir = meta.is_dir() && name.len() == 36 && name.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        let transcript = meta.is_file() && name.ends_with(".jsonl");
        if !(session_dir || transcript) {
            continue; // memory/ e o resto ficam
        }
        if meta.modified().ok().and_then(&day_of).is_none_or(|d| d >= today) {
            continue;
        }
        // O nome da pasta não é único (`x\swamp` e `x-swamp` dão o mesmo): só sai o que é mesmo do lar.
        let jsonl = if session_dir { dir.join(format!("{name}.jsonl")) } else { path.clone() };
        if !written_in(&jsonl, lar) {
            continue;
        }
        let ok = if session_dir { std::fs::remove_dir_all(&path).is_ok() } else { std::fs::remove_file(&path).is_ok() };
        gone += usize::from(ok);
    }
    gone
}

/// O transcript foi gravado com o cwd no lar? (lê no máximo 256 KiB; ilegível ou sem `cwd` = não).
fn written_in(jsonl: &Path, lar: &Path) -> bool {
    use std::io::{BufRead, Read};
    let norm = |p: &str| p.trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    let want = norm(&lar.display().to_string());
    let Ok(f) = std::fs::File::open(jsonl) else { return false };
    std::io::BufReader::new(f.take(256 * 1024)).lines().map_while(Result::ok).find_map(|l| serde_json::from_str::<Value>(&l).ok()?.get("cwd")?.as_str().map(norm)).is_some_and(|cwd| cwd == want)
}

/// Antes de cada sessão: o `.claude` do lar só pode ter permissões. Um `settings.json` ali (que o app nunca
/// grava) recusa a sessão; do `settings.local.json` sai tudo o que não for `permissions` (hooks, env, MCP…),
/// caso algo tenha passado pelo `deny` (caixa de letra, caminho alternativo).
pub fn sanitize_lar(root: &Path) -> Result<(), String> {
    let dot = root.join(".claude");
    if dot.join("settings.json").exists() {
        return Err(fmt(t!("{} tem um settings.json que não é do Frog Devland. Tire ou renomeie para o Wooglet voltar.", "{} has a settings.json that isn't from Frog Devland. Remove or rename it to bring Wooglet back."), &[&dot.display()]));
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

/// `mcp.json` do Wooglet: o servidor com o nome da instância (`name`) na porta e, com token, o cabeçalho
/// `Authorization: Bearer <token>`. Puro.
fn mcp_json(port: u16, name: &str, token: &str) -> String {
    let raw = MCP.replace("__PORT__", &port.to_string()).replace("\"frog-devland\"", &format!("\"{name}\""));
    if token.is_empty() {
        return raw;
    }
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&raw) else { return raw };
    if let Some(servers) = v.get_mut("mcpServers").and_then(serde_json::Value::as_object_mut) {
        for s in servers.values_mut() {
            s["headers"] = serde_json::json!({ "Authorization": format!("Bearer {token}") });
        }
    }
    v.to_string()
}

/// Instala ou atualiza o lar em `root` e a config do app em `app`.
pub fn install(root: &Path, app: &Path, p: &Params) -> Result<Report, String> {
    use nilo::limpeza::{real_dir, write_if_changed};
    // Não toma uma pasta `swamp` que já existia e não é do Wooglet.
    let state = load_state(root);
    let owned = state.is_some();
    if !owned && std::fs::read_dir(root).is_ok_and(|mut d| d.next().is_some()) {
        return Err(fmt(t!("{} já existe e não é do Wooglet. Renomeie ou esvazie a pasta.", "{} already exists and isn't Wooglet's. Rename or empty the folder."), &[&root.display()]));
    }
    let mut state = state.unwrap_or_default();
    real_dir(root)?;
    real_dir(app)?;
    nilo::limpeza::ensure_notes(p.notes)?;
    let base = std::fs::canonicalize(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut report = Report::default();

    // Config do app: sempre a do repo.
    let app_base = std::fs::canonicalize(app).map_err(|e| format!("{}: {e}", app.display()))?;
    let mut app_files = vec![("settings.json", settings(p, root, app)?), ("persona.md", for_model(p.lang, PERSONA[0], PERSONA[1]).to_string())];
    match p.mcp_port {
        Some(port) => app_files.push(("mcp.json", mcp_json(port, frog_devland_win::app::app_name(), p.mcp_token))),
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

    #[test]
    fn chosen_home_must_be_inside_the_profile() {
        let prof = std::path::Path::new(r"C:\Users\eu");
        assert!(chosen_ok(std::path::Path::new(r"C:\Users\eu\wooglet"), prof));
        assert!(chosen_ok(std::path::Path::new(r"c:/users/eu/docs/lar"), prof));
        assert!(!chosen_ok(std::path::Path::new(r"C:\Users\eu"), prof), "o perfil inteiro não");
        assert!(!chosen_ok(std::path::Path::new(r"C:\Windows\x"), prof));
        assert!(!chosen_ok(std::path::Path::new(r"C:\Users\eu\..\outro"), prof));
        assert!(!chosen_ok(std::path::Path::new(r"C:\Users\eu2\x"), prof), "prefixo não basta");
    }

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
        let mut p = Params { lang: Lang::PtBr, hook: Some(hook), statusline: None, mcp_port: Some(7457), mcp_token: "", notes: &notes };
        let r = install(&root, &app, &p).unwrap();
        assert!(r.written.iter().any(|f| f == "CLAUDE.md"));
        let s = std::fs::read_to_string(app.join("settings.json")).unwrap();
        assert!(s.contains(r#"\"C:/Program Files/Frog Devland/frog-swamp-hook.exe\" session-start \""#), "{s}");
        assert!(s.contains(r#""Edit(./.claude/**)""#) && s.contains(r#""Write(./.mcp.json)""#), "deny da própria config");
        assert!(!s.contains("statusLine") && !["__HOOK__", "__LAR__", "__APP__", "__APPPOSIX__", "__STATUSLINE__"].iter().any(|m| s.contains(m)), "sem marcadores sobrando");
        let mcp = std::fs::read_to_string(app.join("mcp.json")).unwrap();
        assert!(mcp.contains("127.0.0.1:7457") && !mcp.contains("Authorization"), "sem token, sem cabeçalho");
        assert!(!root.join(r".claude\settings.json").exists() && !root.join(".mcp.json").exists(), "a config não fica no cwd");
        assert!(notes.join("NOTAS.md").is_file());
        assert_eq!(install(&root, &app, &p).unwrap(), Report::default(), "de novo: nada muda");
        // Token novo: o mcp.json é regravado com o cabeçalho (como na troca de porta).
        p.mcp_token = "abcdefghijklmnop_-12";
        install(&root, &app, &p).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(app.join("mcp.json")).unwrap()).unwrap();
        let server = v["mcpServers"].as_object().unwrap().values().next().unwrap();
        assert_eq!(server["headers"]["Authorization"], "Bearer abcdefghijklmnop_-12");
        assert_eq!(server["url"], "http://127.0.0.1:7457/mcp");
        p.mcp_token = "";
        // Outro idioma: tudo o que ninguém editou troca, a memória fica; e volta igual.
        let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let (pt, agora) = (read("CLAUDE.md"), read(r"memoria\agora.md"));
        p.lang = Lang::En;
        assert_eq!(install(&root, &app, &p).unwrap().kept, Vec::<String>::new());
        assert!(read("CLAUDE.md").starts_with("# ") && read("CLAUDE.md") != pt && read(r"memoria\agora.md") == agora);
        assert_eq!(std::fs::read_to_string(app.join("persona.md")).unwrap(), PERSONA[1]);
        let en = std::fs::read_to_string(app.join("settings.json")).unwrap();
        assert!(en.contains("pre-compact en\"") && en.contains(r#"\" en""#), "{en}");
        p.lang = Lang::PtBr;
        install(&root, &app, &p).unwrap();
        assert_eq!(read("CLAUDE.md"), pt);
        assert_eq!(std::fs::read_to_string(app.join("settings.json")).unwrap(), s, "em português, igual ao de sempre");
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
    fn conversas_de_dias_anteriores_saem_e_a_memoria_fica() {
        let dir = tmp("d");
        std::fs::create_dir_all(dir.join("memory")).unwrap();
        std::fs::create_dir_all(dir.join("73df42e4-2224-433d-8c11-a6b8d3901367").join("subagents")).unwrap();
        let lar = Path::new(r"C:\Users\x\swamp");
        let mine = "{\"type\":\"user\",\"cwd\":\"C:\\\\Users\\\\x\\\\swamp\"}\n";
        for f in ["velha.jsonl", "hoje.jsonl", "73df42e4-2224-433d-8c11-a6b8d3901367.jsonl"] {
            std::fs::write(dir.join(f), mine).unwrap();
        }
        // Outro projeto com o mesmo nome de pasta (`x-swamp`): não é do lar, fica mesmo velho.
        std::fs::write(dir.join("alheia.jsonl"), "{\"cwd\":\"C:\\\\Users\\\\x-swamp\"}\n").unwrap();
        std::fs::write(dir.join("memory/MEMORY.md"), "x").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86_400);
        for f in ["velha.jsonl", "alheia.jsonl"] {
            std::fs::File::options().write(true).open(dir.join(f)).unwrap().set_modified(old).unwrap();
        }
        // Dia por instante: antes de "ontem" = dia 1; o resto = hoje (dia 2).
        let cut = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
        let day = |t: std::time::SystemTime| Some(if t < cut { (2026, 12, 1) } else { (2026, 12, 2) });
        assert_eq!(prune_transcripts(&dir, lar, (2026, 12, 2), day), 1);
        assert!(!dir.join("velha.jsonl").exists() && dir.join("hoje.jsonl").exists());
        assert!(dir.join("alheia.jsonl").exists(), "pasta de mesmo nome de outro projeto: não apaga");
        assert!(dir.join(r"memory\MEMORY.md").exists(), "a memória do Claude Code fica");
        assert!(dir.join("73df42e4-2224-433d-8c11-a6b8d3901367").exists(), "a pasta de hoje fica");
        assert!(transcripts_dir(Path::new(r"C:\Users\x\swamp")).is_some_and(|p| p.ends_with("C--Users-x-swamp")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nao_toma_pasta_alheia_nem_aceita_caminho_perigoso() {
        let base = tmp("b");
        let (root, app, notes) = (base.join("swamp"), base.join("app"), base.join("notas"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("meu.txt"), "x").unwrap();
        let p = Params { lang: Lang::PtBr, hook: None, statusline: None, mcp_port: None, mcp_token: "", notes: &notes };
        assert!(install(&root, &app, &p).unwrap_err().contains("não é do Wooglet"));
        let evil = Path::new(r"C:\x$(calc)\frog-swamp-hook.exe");
        assert!(quoted(evil).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
