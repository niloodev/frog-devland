//! Agentes de IA de terminal (Claude Code e Codex CLI): o que muda de um para outro (nomes, pastas, como
//! registrar o MCP, onde ficam as skills, como retomar uma sessão). Funções puras + as que rodam o CLI do
//! agente (`register_mcp`, `unregister_mcp`) ou mexem na skill (`install_skill`, `remove_skill`): bloqueiam,
//! fora da UI. Gravação fora da pasta do app só aqui e sempre mínima: um `SKILL.md` (com backup do que não
//! era nosso) e o que o próprio CLI do agente grava no `mcp add`/`mcp remove`. ADR 0007. Sem `unsafe`.
use frog_devland_i18n::{fmt, t};
use std::path::{Path, PathBuf};

pub mod wsl;

/// Um agente de terminal suportado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Claude Code (`claude.exe`).
    Claude,
    /// Codex CLI (`codex.exe`).
    Codex,
}

impl Kind {
    /// Todos, na ordem da tela.
    pub const ALL: [Kind; 2] = [Kind::Claude, Kind::Codex];

    /// Id na config e nos arquivos.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Claude => "claude",
            Kind::Codex => "codex",
        }
    }

    /// Nome na tela (nome próprio: igual em todo idioma).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Claude => "Claude Code",
            Kind::Codex => "Codex",
        }
    }

    /// Pasta das skills do usuário (`home` = perfil): `~/.claude/skills` ou `~/.agents/skills`.
    pub fn skills_dir(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude").join("skills"),
            Kind::Codex => home.join(".agents").join("skills"),
        }
    }

    /// Pasta de config do agente: `~/.claude`, ou a do Codex ([`codex_home`]).
    pub fn config_home(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude"),
            Kind::Codex => codex_home(home),
        }
    }

    /// Arquivo onde o `mcp add` do agente grava (o que recebe backup antes).
    pub fn mcp_config_file(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude.json"),
            Kind::Codex => self.config_home(home).join("config.toml"),
        }
    }
}

/// Pasta do Codex: o `CODEX_HOME`, se for caminho local absoluto (`frog_devland_env::local_path`), ou
/// `<home>\.codex`. A única leitura do `CODEX_HOME` no app.
pub fn codex_home(home: &Path) -> PathBuf {
    codex_home_from(std::env::var_os("CODEX_HOME"), home)
}

fn codex_home_from(env: Option<std::ffi::OsString>, home: &Path) -> PathBuf {
    env.map(PathBuf::from).filter(|p| frog_devland_env::local_path(p)).unwrap_or_else(|| home.join(".codex"))
}

/// `p` é um link simbólico (não seguido).
fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn link_err(p: &Path) -> String {
    fmt(t!("{}: é um link", "{}: is a link"), &[&p.display()])
}

/// Cópia do arquivo de config do agente antes da 1ª mudança nossa, na pasta do app
/// (`%LOCALAPPDATA%\<app>\backup\<agente>-<arquivo>`): uma vez só, guarda o original. Bloqueia.
fn backup_once(kind: Kind, home: &Path) -> Result<(), String> {
    backup_as(&kind.mcp_config_file(home), kind.id())
}

/// [`backup_once`] de `src` com outro prefixo (o do WSL não pode cair no nome do backup do Windows).
fn backup_as(src: &Path, prefix: &str) -> Result<(), String> {
    if !src.is_file() {
        return Ok(());
    }
    let dir = frog_devland_win::app::local_dir().ok_or(t!("pasta do app indisponível", "app folder unavailable"))?.join("backup");
    let file = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dst = dir.join(format!("{prefix}-{file}"));
    if dst.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(src, &dst).map(|_| ())).map_err(|e| fmt(t!("backup de {}: {}", "backup of {}: {}"), &[&src.display(), &e]))
}

/// Argumentos do `<agente> mcp add` para o servidor `name` em `url` (HTTP), com o token no cabeçalho
/// quando houver. Puro.
pub fn mcp_add_args(kind: Kind, name: &str, url: &str, token: Option<&str>) -> Vec<String> {
    let s = |v: &str| v.to_owned();
    let mut a = match kind {
        Kind::Claude => vec![s("mcp"), s("add"), s("--transport"), s("http"), s("--scope"), s("user"), s(name), s(url)],
        Kind::Codex => vec![s("mcp"), s("add"), s(name), s("--url"), s(url)],
    };
    if let (Kind::Claude, Some(t)) = (kind, token.filter(|t| !t.is_empty())) {
        a.extend([s("--header"), format!("Authorization: Bearer {t}")]);
    }
    a
}

/// Argumentos do `<agente> mcp remove` (o registro antigo sai antes do novo: a porta pode ter mudado). Puro.
pub fn mcp_remove_args(kind: Kind, name: &str) -> Vec<String> {
    match kind {
        Kind::Claude => ["mcp", "remove", "--scope", "user", name].map(str::to_owned).to_vec(),
        Kind::Codex => ["mcp", "remove", name].map(str::to_owned).to_vec(),
    }
}

/// Nome de servidor MCP aceito (vai em argumento e em chave TOML): `[a-z0-9-]`, 1–40.
pub fn mcp_name_ok(name: &str) -> bool {
    (1..=40).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Registra o MCP no agente (remove o antigo, adiciona o novo). No Codex, o token vai como
/// `http_headers.Authorization` no `config.toml` (só essa chave). O arquivo que o CLI muda é copiado antes,
/// uma vez, para a pasta do app. Bloqueia.
pub fn register_mcp(kind: Kind, exe: &Path, home: &Path, name: &str, url: &str, token: Option<&str>) -> Result<(), String> {
    use frog_devland_win::launch::output_timeout;
    if !mcp_name_ok(name) || !url.starts_with("http://127.0.0.1:") {
        return Err(t!("nome ou endereço do MCP inválido", "invalid MCP name or address").into());
    }
    // O original fica guardado antes de o CLI do agente mexer no arquivo.
    backup_once(kind, home)?;
    let limit = Some(std::time::Duration::from_secs(60));
    let (remove, add) = (mcp_remove_args(kind, name), mcp_add_args(kind, name, url, token));
    let _ = output_timeout(exe, &remove.iter().map(String::as_str).collect::<Vec<_>>(), 64 * 1024, limit);
    let (ok, out, err) = output_timeout(exe, &add.iter().map(String::as_str).collect::<Vec<_>>(), 64 * 1024, limit).map_err(|e| e.to_string())?;
    if !ok {
        let msg = String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).trim().chars().take(200).collect::<String>();
        return Err(if msg.is_empty() { fmt(t!("{} mcp add falhou", "{} mcp add failed"), &[&kind.name()]) } else { msg });
    }
    if let (Kind::Codex, Some(t)) = (kind, token.filter(|t| !t.is_empty())) {
        codex_token(&Kind::Codex.mcp_config_file(home), name, t)?;
    }
    Ok(())
}

/// Tira o MCP `name` do agente pelo CLI (`mcp remove`), com a cópia única do arquivo antes. Erro = o CLI
/// recusou (talvez não estivesse lá). Bloqueia.
pub fn unregister_mcp(kind: Kind, exe: &Path, home: &Path, name: &str) -> Result<(), String> {
    if !mcp_name_ok(name) {
        return Err(t!("nome do MCP inválido", "invalid MCP name").into());
    }
    backup_once(kind, home)?;
    let args = mcp_remove_args(kind, name);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, out, err) = frog_devland_win::launch::output_timeout(exe, &argv, 64 * 1024, Some(std::time::Duration::from_secs(60))).map_err(|e| e.to_string())?;
    if !ok {
        let msg = String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).trim().chars().take(200).collect::<String>();
        return Err(if msg.is_empty() { fmt(t!("{} mcp remove falhou", "{} mcp remove failed"), &[&kind.name()]) } else { msg });
    }
    Ok(())
}

/// O MCP `name` já está no arquivo que o `mcp add` do agente grava (sem rodar o CLI). Bloqueia (disco).
pub fn is_registered(kind: Kind, home: &Path, name: &str) -> bool {
    std::fs::read_to_string(kind.mcp_config_file(home)).is_ok_and(|t| registered_in(kind, &t, name))
}

/// O texto do arquivo do agente ([`Kind::mcp_config_file`]) tem o servidor `name`. Heurística sem parse:
/// `"<name>"` no JSON do Claude Code; a tabela `[mcp_servers.<name>]` no TOML do Codex. Puro.
pub fn registered_in(kind: Kind, text: &str, name: &str) -> bool {
    match kind {
        Kind::Claude => text.contains(&format!("\"{name}\"")),
        Kind::Codex => text.contains(&format!("mcp_servers.{name}]")) || text.contains(&format!("mcp_servers.\"{name}\"]")),
    }
}

/// Põe `Authorization: Bearer <token>` em `[mcp_servers.<name>].http_headers` (só essa chave; o original
/// já foi guardado por `backup_once`). Recusa link (o rename trocaria o link por um arquivo). Bloqueia.
fn codex_token(path: &Path, name: &str, token: &str) -> Result<(), String> {
    if is_link(path) {
        return Err(link_err(path));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = with_codex_header(&text, name, token)?;
    if new != text {
        let tmp = path.with_extension("toml.frog-devland.tmp");
        std::fs::write(&tmp, &new).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Puro: o `config.toml` do Codex com o cabeçalho do token no servidor `name` (que o `mcp add` criou).
pub fn with_codex_header(text: &str, name: &str, token: &str) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| fmt(t!("config.toml do Codex: {}", "Codex config.toml: {}"), &[&e]))?;
    let server = doc
        .get_mut("mcp_servers")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|t| t.get_mut(name))
        .and_then(toml_edit::Item::as_table_like_mut)
        .ok_or_else(|| fmt(t!("servidor '{}' não está no config.toml do Codex", "server '{}' is not in the Codex config.toml"), &[&name]))?;
    let mut headers = toml_edit::InlineTable::new();
    headers.insert("Authorization", format!("Bearer {token}").into());
    server.insert("http_headers", toml_edit::value(headers));
    Ok(doc.to_string())
}

/// Marca das skills que o app instala (a do usuário com o mesmo nome nunca é sobrescrita).
pub const SKILL_MARK: &str = "Skill do Frog Devland";

/// Instala (ou atualiza) a skill `name` em `<skills do agente>/<name>/SKILL.md`. Se já existir uma que não é
/// nossa (sem [`SKILL_MARK`]), a nossa vai para `SKILL.md.novo` e a dela fica. Devolve o caminho gravado.
/// Bloqueia.
pub fn install_skill(kind: Kind, home: &Path, name: &str, body: &str) -> Result<PathBuf, String> {
    if !mcp_name_ok(name) || !body.contains(SKILL_MARK) {
        return Err(t!("skill inválida", "invalid skill").into());
    }
    let dir = kind.skills_dir(home).join(name);
    // Sem seguir link: a pasta tem que ser uma pasta de verdade (ou não existir).
    if is_link(&dir) {
        return Err(link_err(&dir));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("SKILL.md");
    // Nossa só com a marca (ou sem arquivo): ilegível (UTF-16, travado) conta como do usuário.
    let ours = match std::fs::read_to_string(&file) {
        Ok(t) => t.contains(SKILL_MARK),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    };
    let target = if ours { file } else { dir.join("SKILL.md.novo") };
    if std::fs::read_to_string(&target).ok().as_deref() != Some(body) {
        std::fs::write(&target, body).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    Ok(target)
}

/// Arquivo existe e tem a [`SKILL_MARK`] (o link conta como não nosso).
fn marked(f: &Path) -> bool {
    !is_link(f) && std::fs::read_to_string(f).is_ok_and(|t| t.contains(SKILL_MARK))
}

/// A skill `name` do agente é a nossa (`SKILL.md` com a [`SKILL_MARK`]). Bloqueia (disco).
pub fn skill_is_ours(kind: Kind, home: &Path, name: &str) -> bool {
    mcp_name_ok(name) && !is_link(&kind.skills_dir(home).join(name)) && marked(&kind.skills_dir(home).join(name).join("SKILL.md"))
}

/// Tira a skill `name`: apaga `SKILL.md` e `SKILL.md.novo` só se tiverem a [`SKILL_MARK`] (a do usuário
/// fica) e a pasta, se ficar vazia. Recusa link. `Ok(true)` = apagou algo. Bloqueia.
pub fn remove_skill(kind: Kind, home: &Path, name: &str) -> Result<bool, String> {
    if !mcp_name_ok(name) {
        return Err(t!("skill inválida", "invalid skill").into());
    }
    let dir = kind.skills_dir(home).join(name);
    if is_link(&dir) {
        return Err(link_err(&dir));
    }
    let mut removed = false;
    for f in [dir.join("SKILL.md"), dir.join("SKILL.md.novo")] {
        if is_link(&f) {
            return Err(link_err(&f));
        }
        if marked(&f) {
            std::fs::remove_file(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            removed = true;
        }
    }
    // Só sai vazia (`remove_dir` não apaga pasta com algo dentro).
    let _ = std::fs::remove_dir(&dir);
    Ok(removed)
}

/// Id de sessão aceito para retomar (vira argumento): 8–64 de hex e `-`, sem `-` no início.
pub fn session_id_ok(id: &str) -> bool {
    (8..=64).contains(&id.len()) && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Argumentos para retomar a sessão `id` (já validado). Puro.
pub fn resume_args(kind: Kind, id: &str) -> Vec<String> {
    match kind {
        Kind::Claude => vec!["--resume".into(), id.into()],
        Kind::Codex => vec!["resume".into(), id.into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_args_per_agent() {
        let url = "http://127.0.0.1:7457/mcp";
        assert_eq!(mcp_add_args(Kind::Claude, "frog-devland", url, None), ["mcp", "add", "--transport", "http", "--scope", "user", "frog-devland", url]);
        let with_token = mcp_add_args(Kind::Claude, "frog-devland", url, Some("abc"));
        assert_eq!(with_token[with_token.len() - 2..], ["--header", "Authorization: Bearer abc"]);
        assert_eq!(mcp_add_args(Kind::Codex, "frog-devland", url, Some("abc")), ["mcp", "add", "frog-devland", "--url", url], "Codex: token vai no config.toml");
        assert_eq!(mcp_remove_args(Kind::Codex, "frog-devland-dev"), ["mcp", "remove", "frog-devland-dev"]);
        assert!(!mcp_name_ok("a b") && !mcp_name_ok("") && mcp_name_ok("frog-devland-dev"));
    }

    #[test]
    fn codex_header_only_touches_our_server() {
        let cfg = "model = \"gpt-5\" # meu modelo\n\n[mcp_servers.outro]\ncommand = \"x\"\n\n[mcp_servers.frog-devland]\nurl = \"http://127.0.0.1:7457/mcp\"\n";
        let out = with_codex_header(cfg, "frog-devland", "abc").unwrap();
        assert!(out.contains("model = \"gpt-5\" # meu modelo") && out.contains("command = \"x\""), "{out}");
        assert!(out.contains("http_headers = { Authorization = \"Bearer abc\" }"), "{out}");
        assert!(with_codex_header(cfg, "nao-existe", "abc").is_err());
    }

    #[test]
    fn skills_never_overwrite_the_users() {
        let home = std::env::temp_dir().join(format!("agents-skill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let body = format!("---\nname: tarefas\n---\n{SKILL_MARK}.\n");
        let p = install_skill(Kind::Codex, &home, "tarefas", &body).unwrap();
        assert_eq!(p, home.join(r".agents\skills\tarefas\SKILL.md"));
        // A do usuário com o mesmo nome fica; a nossa vai para `.novo`.
        std::fs::write(&p, "minha skill").unwrap();
        let q = install_skill(Kind::Codex, &home, "tarefas", &body).unwrap();
        assert_eq!(q.file_name().unwrap(), "SKILL.md.novo");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "minha skill");
        assert!(install_skill(Kind::Claude, &home, "x", "sem marca").is_err());
        // Remover: a do usuário fica (só a nossa `.novo` sai) e a pasta continua.
        assert!(!skill_is_ours(Kind::Claude, &home, "x") && !skill_is_ours(Kind::Codex, &home, "tarefas"), "a do usuário não é nossa");
        assert_eq!(remove_skill(Kind::Codex, &home, "tarefas"), Ok(true));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "minha skill");
        assert!(!q.exists() && p.parent().unwrap().is_dir());
        // Só a nossa: apagada e a pasta vazia sai junto.
        std::fs::remove_file(&p).unwrap();
        install_skill(Kind::Codex, &home, "tarefas", &body).unwrap();
        assert!(skill_is_ours(Kind::Codex, &home, "tarefas"));
        assert_eq!(remove_skill(Kind::Codex, &home, "tarefas"), Ok(true));
        assert!(!p.parent().unwrap().exists());
        assert_eq!(remove_skill(Kind::Codex, &home, "tarefas"), Ok(false), "nada lá");
        assert!(remove_skill(Kind::Codex, &home, "../x").is_err());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn codex_home_only_from_a_local_absolute_path() {
        let home = Path::new(r"C:\Users\eu");
        let from = |v: &str| codex_home_from(Some(v.into()), home);
        assert_eq!(from(r"D:\codex"), PathBuf::from(r"D:\codex"));
        assert_eq!(from(r"\\servidor\x\.codex"), home.join(".codex"), "UNC");
        assert_eq!(from(r"C:\Users\..\x"), home.join(".codex"), "..");
        assert_eq!(from("relativo"), home.join(".codex"));
        assert_eq!(codex_home_from(None, home), home.join(".codex"));
        assert_eq!(Kind::Codex.mcp_config_file(home).file_name().unwrap(), "config.toml");
    }

    #[test]
    fn registered_by_agent_file() {
        let claude = r#"{"mcpServers":{"frog-devland":{"type":"http","url":"http://127.0.0.1:7457/mcp"}}}"#;
        assert!(registered_in(Kind::Claude, claude, "frog-devland"));
        assert!(!registered_in(Kind::Claude, claude, "frog-devland-dev"), "a de teste é outra");
        let codex = "[mcp_servers.frog-devland]\nurl = \"x\"\n[mcp_servers.\"frog-devland-dev\"]\nurl = \"y\"\n";
        assert!(registered_in(Kind::Codex, codex, "frog-devland") && registered_in(Kind::Codex, codex, "frog-devland-dev"));
        assert!(!registered_in(Kind::Codex, "[mcp_servers.frog-devland-x]\n", "frog-devland"));
        assert!(!is_registered(Kind::Claude, Path::new(r"C:\nao\existe"), "frog-devland"));
    }

    #[test]
    fn codex_token_refuses_a_link() {
        let dir = std::env::temp_dir().join(format!("agents-codex-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = "[mcp_servers.frog-devland]\nurl = \"http://127.0.0.1:7457/mcp\"\n";
        std::fs::write(dir.join("real.toml"), cfg).unwrap();
        // Arquivo de verdade: grava só o cabeçalho.
        std::fs::copy(dir.join("real.toml"), dir.join("plain.toml")).unwrap();
        codex_token(&dir.join("plain.toml"), "frog-devland", "abc").unwrap();
        assert!(std::fs::read_to_string(dir.join("plain.toml")).unwrap().contains("Bearer abc"));
        // Criar link pede o modo de desenvolvedor (ou admin) no Windows: sem ele, não há o que testar.
        if std::os::windows::fs::symlink_file(dir.join("real.toml"), dir.join("config.toml")).is_ok() {
            let e = codex_token(&dir.join("config.toml"), "frog-devland", "abc").unwrap_err();
            assert!(e.contains("link"), "{e}");
            assert!(is_link(&dir.join("config.toml")), "o link fica");
            assert_eq!(std::fs::read_to_string(dir.join("real.toml")).unwrap(), cfg, "nada gravado");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resume_per_agent() {
        assert!(session_id_ok("0b1c2d3e-aaaa") && !session_id_ok("-rf") && !session_id_ok("abc"));
        assert!(session_id_ok("c00ea624-a8e4-4eb5-afe4-772481c7b033"));
        assert!(!session_id_ok("--dangerously-skip-permissions"), "não vira opção");
        assert!(!session_id_ok("c00ea624 & calc"), "só hex e -");
        assert_eq!(resume_args(Kind::Codex, "0b1c2d3e"), ["resume", "0b1c2d3e"]);
        assert_eq!(resume_args(Kind::Claude, "0b1c2d3e"), ["--resume", "0b1c2d3e"]);
    }
}
