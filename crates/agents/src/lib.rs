//! Agentes de IA de terminal (Claude Code e Codex CLI): o que muda de um para outro (nomes, pastas, como
//! registrar o MCP, onde ficam as skills, como retomar uma sessão). Funções puras + as que rodam o CLI do
//! agente (`register_mcp`, `version`) ou gravam a skill (`install_skill`): bloqueiam, fora da UI. Gravação
//! fora da pasta do app só aqui e sempre mínima: um `SKILL.md` (com backup do que não era nosso) e o que o
//! próprio CLI do agente grava no `mcp add`. ADR 0007. Sem `unsafe`.
use frog_devland_i18n::{fmt, t};
use std::path::{Path, PathBuf};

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

    /// Arquivo de instruções que o agente lê na pasta de trabalho.
    pub fn instructions_file(self) -> &'static str {
        match self {
            Kind::Claude => "CLAUDE.md",
            Kind::Codex => "AGENTS.md",
        }
    }

    /// Pasta das skills do usuário (`home` = perfil): `~/.claude/skills` ou `~/.agents/skills`.
    pub fn skills_dir(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude").join("skills"),
            Kind::Codex => home.join(".agents").join("skills"),
        }
    }

    /// Pasta de config do agente: `~/.claude`, ou `~/.codex` (o `CODEX_HOME`, se for caminho local absoluto).
    pub fn config_home(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude"),
            Kind::Codex => std::env::var_os("CODEX_HOME").map(PathBuf::from).filter(|p| local_abs(p)).unwrap_or_else(|| home.join(".codex")),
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

/// Caminho absoluto de disco local (`C:\…`), sem `..` nem UNC. Puro.
pub fn local_abs(p: &Path) -> bool {
    use std::path::{Component, Prefix};
    let mut c = p.components();
    matches!(c.next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_)))
        && matches!(c.next(), Some(Component::RootDir))
        && c.all(|x| matches!(x, Component::Normal(_)))
}

/// Cópia do arquivo de config do agente antes da 1ª mudança nossa, na pasta do app
/// (`%LOCALAPPDATA%\<app>\backup\<agente>-<arquivo>`): uma vez só, guarda o original. Bloqueia.
fn backup_once(kind: Kind, home: &Path) -> Result<(), String> {
    let src = kind.mcp_config_file(home);
    if !src.is_file() {
        return Ok(());
    }
    let dir = frog_devland_win::app::local_dir().ok_or(t!("pasta do app indisponível", "app folder unavailable"))?.join("backup");
    let file = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dst = dir.join(format!("{}-{file}", kind.id()));
    if dst.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&src, &dst).map(|_| ())).map_err(|e| fmt(t!("backup de {}: {}", "backup of {}: {}"), &[&src.display(), &e]))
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
        codex_token(&Kind::Codex.config_home(home).join("config.toml"), name, t)?;
    }
    Ok(())
}

/// Põe `Authorization: Bearer <token>` em `[mcp_servers.<name>].http_headers` (só essa chave; o original
/// já foi guardado por `backup_once`). Bloqueia.
fn codex_token(path: &Path, name: &str, token: &str) -> Result<(), String> {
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
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(fmt(t!("{}: é um link", "{}: is a link"), &[&dir.display()]));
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

/// `<exe> --version` (primeira linha, até 80 caracteres). Bloqueia (até 10 s).
pub fn version(exe: &Path) -> Option<String> {
    let (ok, out, _) = frog_devland_win::launch::output_timeout(exe, &["--version"], 4096, Some(std::time::Duration::from_secs(10))).ok()?;
    let s = String::from_utf8_lossy(&out);
    let line = s.lines().next()?.trim();
    (ok && !line.is_empty()).then(|| line.chars().take(80).collect())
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
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn codex_home_only_from_a_local_absolute_path() {
        assert!(local_abs(Path::new(r"C:\Users\eu\.codex")));
        assert!(!local_abs(Path::new(r"\\servidor\x\.codex")), "UNC");
        assert!(!local_abs(Path::new(r"C:\Users\..\x")), "..");
        assert!(!local_abs(Path::new("relativo")));
    }

    #[test]
    fn resume_per_agent() {
        assert!(session_id_ok("0b1c2d3e-aaaa") && !session_id_ok("-rf") && !session_id_ok("abc"));
        assert_eq!(resume_args(Kind::Codex, "0b1c2d3e"), ["resume", "0b1c2d3e"]);
        assert_eq!(resume_args(Kind::Claude, "0b1c2d3e"), ["--resume", "0b1c2d3e"]);
        assert_eq!(Kind::Codex.instructions_file(), "AGENTS.md");
    }
}
