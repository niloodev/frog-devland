//! Ligar/desligar a `statusLine` do Claude Code (`~/.claude/settings.json`, no Windows e no WSL) no
//! `frog-statusline.exe`. Só a chave `statusLine` muda; o resto do arquivo fica como está (ordem das chaves
//! mantida). Antes de ligar, o arquivo inteiro vai para `settings<tag>.backup.json` e a status line anterior
//! para `previous-statusline<tag>.json`, em `%LOCALAPPDATA%\<app>\claude` (desligar a devolve).
use frog_devland_i18n::{fmt, t};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Teto do `settings.json` lido.
const MAX_SETTINGS: u64 = 1024 * 1024;

/// Status line configurada hoje.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// Nenhuma.
    None,
    /// A nossa (`frog-statusline.exe`).
    Ours,
    /// Outra (o comando, só para mostrar).
    Other(String),
}

/// Comando da status line de um `settings.json` já lido.
fn current(v: &Value) -> Option<&str> {
    v.get("statusLine").filter(|s| !s.is_null()).map(|s| s.get("command").and_then(Value::as_str).unwrap_or_default())
}

/// O comando roda o nosso exe: o programa (1ª palavra, sem aspas) termina em `frog-statusline.exe`.
/// Um script do usuário que só cita o nome não conta.
fn is_ours(cmd: &str) -> bool {
    is_ours_for(cmd, frog_devland_win::app::instance())
}

/// [`is_ours`] para a instância `inst`: só a linha **dela** (sem sufixo na padrão, `--instance <nome>` na de
/// teste). A linha de outra instância conta como do usuário: nunca é trocada nem apagada como se fosse nossa.
fn is_ours_for(cmd: &str, inst: Option<&str>) -> bool {
    let c = cmd.trim();
    let prog = match c.chars().next() {
        Some(q @ ('"' | '\'')) => c[1..].split(q).next().unwrap_or_default(),
        _ => c.split_whitespace().next().unwrap_or_default(),
    };
    let name = prog.rsplit(['/', '\\']).next().unwrap_or_default();
    let used = prog.len() + if c.starts_with(['"', '\'']) { 2 } else { 0 };
    // Depois do programa, só o `--instance <nome>` desta instância (nada na padrão).
    let rest = c.get(used..).unwrap_or("x").trim();
    let args_ok = match inst {
        None => rest.is_empty(),
        Some(n) => rest.strip_prefix("--instance ").is_some_and(|r| r.trim() == n),
    };
    name.eq_ignore_ascii_case(claude_status::EXE) && args_ok
}

/// Estado da `statusLine` num `settings.json` já lido.
pub fn state(v: &Value) -> Line {
    match current(v) {
        None => Line::None,
        Some(cmd) if is_ours(cmd) => Line::Ours,
        Some(cmd) => Line::Other(cmd.chars().filter(|c| !c.is_control()).take(120).collect()),
    }
}

/// Caminho que pode ir num comando de shell sem virar outra coisa (sh e cmd): sem `$`, crase, aspas, `%`,
/// `!` nem controle.
fn shell_safe(s: &str) -> bool {
    !s.chars().any(|c| c.is_control() || matches!(c, '$' | '`' | '"' | '\'' | '%' | '!'))
}

/// Comando da status line para o `exe` no Windows: barras normais e entre aspas (Git Bash e cmd).
pub fn command(exe: &Path) -> String {
    format!("\"{}\"{}", exe.to_string_lossy().replace('\\', "/"), frog_devland_win::app::instance_suffix())
}

/// Põe a nossa status line; devolve a anterior (para guardar).
pub fn install(v: &mut Value, cmd: &str) -> Result<Option<Value>, String> {
    let obj = v.as_object_mut().ok_or(t!("settings.json não é um objeto", "settings.json isn't an object"))?;
    let mut line = Map::new();
    line.insert("type".into(), Value::String("command".into()));
    line.insert("command".into(), Value::String(cmd.into()));
    line.insert("padding".into(), Value::from(0));
    Ok(obj.insert("statusLine".into(), Value::Object(line)))
}

/// Tira a nossa e devolve a anterior (se havia).
pub fn remove(v: &mut Value, previous: Option<Value>) -> Result<(), String> {
    let obj = v.as_object_mut().ok_or(t!("settings.json não é um objeto", "settings.json isn't an object"))?;
    match previous {
        Some(p) if !p.is_null() => {
            obj.insert("statusLine".into(), p);
        }
        _ => {
            obj.remove("statusLine");
        }
    }
    Ok(())
}

/// JSON com o recuo que o arquivo já usava (4 ou 2 espaços).
pub fn render(v: &Value, original: &str) -> Result<String, String> {
    let indent: &[u8] = if original.contains("\n    \"") { b"    " } else { b"  " };
    let mut out = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(indent);
    let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
    serde::Serialize::serialize(v, &mut ser).map_err(|e| e.to_string())?;
    out.push(b'\n');
    String::from_utf8(out).map_err(|e| e.to_string())
}

/// `~/.claude/settings.json`.
pub fn path() -> Option<PathBuf> {
    crate::data::paths::claude_home().map(|h| h.join("settings.json"))
}

/// Lê o `settings.json` (ausente = objeto vazio). Devolve o texto original junto.
pub fn read(p: &Path) -> Result<(Value, String), String> {
    match std::fs::metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Value::Object(Map::new()), String::new())),
        Err(e) => return Err(e.to_string()),
        Ok(m) if m.len() > MAX_SETTINGS => return Err(t!("settings.json grande demais", "settings.json is too large").into()),
        Ok(_) => {}
    }
    let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| fmt(t!("settings.json inválido: {}", "invalid settings.json: {}"), &[&e]))?;
    Ok((v, text))
}

/// Grava (tmp + rename ao lado). Se o `settings.json` é um link (dotfiles), grava no alvo e o link fica.
fn write(p: &Path, text: &str) -> Result<(), String> {
    let target = match std::fs::symlink_metadata(p) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(p).map_err(|e| fmt(t!("link do settings.json: {}", "settings.json link: {}"), &[&e]))?,
        _ => p.to_path_buf(),
    };
    let tmp = target.with_extension("json.devland.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Um `settings.json` do Claude Code: o do Windows ou o de um `~/.claude` do WSL.
pub struct Target {
    /// O arquivo (no WSL, pelo `\\wsl.localhost`).
    pub settings: PathBuf,
    /// Comando que aponta para o `frog-statusline.exe` (no WSL, pelo `/mnt/…`).
    pub command: String,
    /// Sufixo dos arquivos guardados ("" no Windows, ver [`wsl_tag`]).
    pub tag: String,
}

/// `frog-statusline.exe` ao lado do app, num caminho que pode ir no comando.
pub fn exe() -> Result<PathBuf, String> {
    let exe = frog_devland_win::app::exe().map_err(|e| e.to_string())?.with_file_name(claude_status::EXE);
    if !exe.is_file() {
        return Err(fmt(t!("{} não encontrado ao lado do Frog Devland", "{} not found next to Frog Devland"), &[&claude_status::EXE]));
    }
    if !shell_safe(&exe.to_string_lossy()) {
        return Err(t!("a pasta do Frog Devland tem caracteres que a status line não aceita ($, %, !, aspas)", "the Frog Devland folder has characters the status line doesn't accept ($, %, !, quotes)").into());
    }
    Ok(exe)
}

/// O do Windows (`~/.claude/settings.json`).
pub fn windows() -> Result<Target, String> {
    Ok(Target { settings: path().ok_or(t!("pasta do usuário indisponível", "user folder unavailable"))?, command: command(&exe()?), tag: String::new() })
}

/// Sufixo dos arquivos guardados do WSL (por distro: trocar de distro não devolve a status line errada).
pub fn wsl_tag(distro: &str) -> String {
    format!(".wsl.{distro}")
}

/// O do WSL (`home` = `~/.claude` da distro, pelo `\\wsl.localhost`): o exe do Windows roda pelo interop.
/// Aspas simples: o `sh` não expande nada dentro delas.
pub fn wsl(home: &Path, distro: &str) -> Result<Target, String> {
    let mnt = crate::data::wsl::mnt_path(&exe()?).ok_or(t!("o Frog Devland precisa estar numa unidade local", "Frog Devland needs to be on a local drive"))?;
    Ok(Target { settings: home.join("settings.json"), command: format!("'{mnt}'{}", frog_devland_win::app::instance_suffix()), tag: wsl_tag(distro) })
}

/// O `settings.json` do Claude Code é um só para todas as instâncias: a de teste nunca o grava (ADR 0005).
fn test_instance_guard() -> Result<(), String> {
    if frog_devland_win::app::is_default() { Ok(()) } else { Err(t!("a instância de teste não mexe na status line do Claude Code", "the test instance doesn't touch the Claude Code status line").into()) }
}

/// Uma troca do `settings.json` por vez neste processo.
fn lock() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Liga: backup, guarda a anterior, grava. Já é a nossa noutro caminho (app movido): só troca o comando.
/// `local` = `%LOCALAPPDATA%\<app>\claude`. Bloqueia (disco): fora da UI.
pub fn turn_on(local: &Path, t: &Target) -> Result<Line, String> {
    test_instance_guard()?;
    let _one = lock();
    let (mut v, original) = read(&t.settings)?;
    let was_ours = state(&v) == Line::Ours;
    if was_ours && current(&v) == Some(t.command.as_str()) {
        return Ok(Line::Ours);
    }
    std::fs::create_dir_all(local).map_err(|e| e.to_string())?;
    if !original.is_empty() {
        std::fs::write(local.join(format!("settings{}.backup.json", t.tag)), &original).map_err(|e| format!("backup: {e}"))?;
    }
    let previous = install(&mut v, &t.command)?;
    // A anterior só é guardada se não era a nossa (senão desligar devolveria o caminho velho).
    if !was_ours {
        let prev = serde_json::to_string(&previous.unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
        std::fs::write(local.join(format!("previous-statusline{}.json", t.tag)), prev).map_err(|e| e.to_string())?;
    }
    write(&t.settings, &render(&v, &original)?)?;
    Ok(Line::Ours)
}

/// O app mudou de pasta (versão nova): se a status line é a nossa, só o caminho do comando muda, sem nova
/// confirmação. `command` = o de agora (só pedido se for preciso). Devolve se trocou. Bloqueia: fora da UI.
pub fn follow_app(local: &Path, settings: &Path, tag: &str, command: impl FnOnce() -> Result<String, String>) -> Result<bool, String> {
    if !frog_devland_win::app::is_default() {
        return Ok(false);
    }
    let _one = lock();
    // Uma leitura só: o que foi conferido é o que se grava.
    let (mut v, original) = read(settings)?;
    if state(&v) != Line::Ours {
        return Ok(false);
    }
    let command = command()?;
    if current(&v) == Some(command.as_str()) {
        return Ok(false);
    }
    v["statusLine"]["command"] = Value::String(command);
    let text = render(&v, &original)?;
    std::fs::create_dir_all(local).map_err(|e| e.to_string())?;
    // Outro nome: o backup de antes de ligar fica.
    std::fs::write(local.join(format!("settings{tag}.moved.backup.json")), &original).map_err(|e| format!("backup: {e}"))?;
    // Alguém gravou no meio (o Claude Code): não passa por cima; fica para a próxima abertura.
    if std::fs::read_to_string(settings).map_err(|e| e.to_string())? != original {
        return Err(t!("o settings.json mudou durante a troca", "settings.json changed meanwhile").into());
    }
    write(settings, &text)?;
    Ok(true)
}

/// Desliga: devolve a status line anterior (ou nenhuma). Bloqueia (disco): fora da UI.
pub fn turn_off(local: &Path, settings: &Path, tag: &str) -> Result<Line, String> {
    test_instance_guard()?;
    let _one = lock();
    let (mut v, original) = read(settings)?;
    if state(&v) != Line::Ours {
        return Ok(state(&v));
    }
    let prev_path = local.join(format!("previous-statusline{tag}.json"));
    let previous = crate::data::read_small(&prev_path).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|p| state(&serde_json::json!({ "statusLine": p })) != Line::Ours);
    remove(&mut v, previous)?;
    write(settings, &render(&v, &original)?)?;
    let _ = std::fs::remove_file(prev_path);
    Ok(state(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_keeps_order_and_previous() {
        let text = "{\n    \"z\": 1,\n    \"statusLine\": {\"type\": \"command\", \"command\": \"bash x.sh\"},\n    \"a\": [1, 2]\n}";
        let mut v: Value = serde_json::from_str(text).unwrap();
        assert_eq!(state(&v), Line::Other("bash x.sh".into()));
        let prev = install(&mut v, &command(Path::new(r"C:\a b\frog-statusline.exe"))).unwrap();
        assert_eq!(state(&v), Line::Ours);
        assert_eq!(v["statusLine"]["command"], "\"C:/a b/frog-statusline.exe\"");
        let out = render(&v, text).unwrap();
        assert!(out.find("\"z\"").unwrap() < out.find("\"a\"").unwrap(), "ordem mantida: {out}");
        assert!(out.contains("\n    \"z\""), "recuo de 4 mantido");
        remove(&mut v, prev).unwrap();
        assert_eq!(state(&v), Line::Other("bash x.sh".into()));
    }

    #[test]
    fn remove_without_previous_drops_key() {
        let mut v = serde_json::json!({ "x": true });
        assert_eq!(state(&v), Line::None);
        let prev = install(&mut v, "\"C:/f/frog-statusline.exe\"").unwrap();
        assert!(prev.is_none());
        remove(&mut v, prev).unwrap();
        assert_eq!(v, serde_json::json!({ "x": true }));
        assert!(install(&mut serde_json::json!([1]), "x").is_err(), "raiz que não é objeto");
    }

    #[test]
    fn turn_on_moves_path_and_turn_off_restores() {
        let dir = std::env::temp_dir().join(format!("devland-claude-settings-{}", std::process::id()));
        let local = dir.join("local");
        std::fs::create_dir_all(&local).unwrap();
        let settings = dir.join("settings.json");
        std::fs::write(&settings, "{\n  \"statusLine\": {\"type\": \"command\", \"command\": \"bash mine.sh\"},\n  \"x\": 1\n}").unwrap();
        let t = |cmd: &str| Target { settings: settings.clone(), command: cmd.into(), tag: String::new() };
        assert_eq!(turn_on(&local, &t("\"C:/old/frog-statusline.exe\"")).unwrap(), Line::Ours);
        // App movido: o comando troca, e a anterior guardada continua sendo a do usuário.
        assert_eq!(turn_on(&local, &t("\"C:/new/frog-statusline.exe\"")).unwrap(), Line::Ours);
        let (v, _) = read(&settings).unwrap();
        assert_eq!(v["statusLine"]["command"], "\"C:/new/frog-statusline.exe\"");
        assert_eq!(turn_off(&local, &settings, "").unwrap(), Line::Other("bash mine.sh".into()));
        let (v, _) = read(&settings).unwrap();
        assert_eq!(v["x"], 1, "o resto do arquivo fica");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn follow_app_only_moves_our_own_line() {
        let dir = std::env::temp_dir().join(format!("devland-claude-follow-{}", std::process::id()));
        let local = dir.join("local");
        std::fs::create_dir_all(&local).unwrap();
        let settings = dir.join("settings.json");
        let new = "\"C:/v2/frog-statusline.exe\"";
        let follow = || follow_app(&local, &settings, "", || Ok(new.into()));
        // Desligada ou de outro programa: o arquivo não muda, e um exe ausente não vira erro.
        for text in ["{\"x\": 1}", "{\"statusLine\": {\"command\": \"bash mine.sh\"}}"] {
            std::fs::write(&settings, text).unwrap();
            assert_eq!(follow_app(&local, &settings, "", || Err("sem exe".into())), Ok(false));
            assert_eq!(std::fs::read_to_string(&settings).unwrap(), text);
        }
        // A nossa, da pasta da versão anterior: só o caminho muda; o backup de antes de ligar fica.
        let old = r#"{"statusLine": {"type": "command", "command": "\"C:/v1/frog-statusline.exe\"", "padding": 2, "y": 3}, "x": 1}"#;
        std::fs::write(&settings, old).unwrap();
        std::fs::write(local.join("settings.backup.json"), "antes").unwrap();
        assert_eq!(follow_app(&local, &settings, "", || Err("sem exe".into())), Err("sem exe".into()));
        assert_eq!(follow(), Ok(true));
        let (v, _) = read(&settings).unwrap();
        assert_eq!(v, serde_json::json!({"statusLine": {"type": "command", "command": new, "padding": 2, "y": 3}, "x": 1}));
        assert_eq!(std::fs::read_to_string(local.join("settings.backup.json")).unwrap(), "antes");
        assert_eq!(std::fs::read_to_string(local.join("settings.moved.backup.json")).unwrap(), old);
        assert_eq!(follow(), Ok(false), "já em dia");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ours_only_when_it_runs_our_exe() {
        assert!(is_ours("\"C:/a b/frog-statusline.exe\""));
        assert!(is_ours("'/mnt/c/x/frog-statusline.exe'"));
        assert!(is_ours("C:/x/FROG-STATUSLINE.EXE"));
        assert!(!is_ours("bash ~/sl.sh frog-statusline.exe"), "script do usuário que só cita o nome");
        assert!(!is_ours("\"C:/x/frog-statusline.exe\" && rm x"));
        assert!(!is_ours("frog-statusline.exe.bak"));
        assert!(!is_ours("\"C:/x/frog-statusline.exe\" --other"));
        // Cada instância só reconhece a própria linha (a de teste nunca toma a do usuário, nem o contrário).
        let (default, dev) = ("\"C:/x/frog-statusline.exe\"", "\"C:/x/frog-statusline.exe\" --instance dev");
        assert!(is_ours_for(default, None) && !is_ours_for(dev, None));
        assert!(is_ours_for(dev, Some("dev")) && !is_ours_for(default, Some("dev")));
        assert!(!is_ours_for(dev, Some("outra")));
        assert!(!is_ours_for("\"C:/x/frog-statusline.exe\" --instance ../x", Some("dev")));
    }

    #[test]
    fn shell_unsafe_paths_refused() {
        assert!(shell_safe(r"C:\Users\eu\Programs\frog-devland\frog-statusline.exe"));
        for bad in [r"C:\x\$(calc)\a.exe", r"C:\a%PATH%b\a.exe", r"C:\it's\a.exe", "C:\\a`b\\a.exe", r"C:\a!b\a.exe"] {
            assert!(!shell_safe(bad), "{bad}");
        }
    }
}
