//! Agentes de IA de terminal (Claude Code, Codex, Copilot CLI, Antigravity e opencode): o que muda de um para
//! outro (nomes, pastas, como registrar o MCP, onde ficam as skills, como retomar uma sessão). Funções puras + as
//! que rodam o CLI do agente (`register_mcp`, `unregister_mcp`) ou mexem na skill (`skills.rs`): bloqueiam, fora
//! da UI. Fora da pasta do app grava o mínimo: `SKILL.md` (o que a pessoa editou fica; a nossa vai para `.novo`) e
//! a config de MCP do agente. ADR 0007. Sem `unsafe`.
use frog_devland_i18n::{fmt, t};
use std::path::{Path, PathBuf};

mod skills;
pub mod wsl;

pub use skills::{SKILL_MARKS, install_skill, put_skill, refresh_skill, remove_skill, skill_is_ours, text_hash, write_if_changed};

/// Um agente de terminal suportado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Claude Code (`claude.exe`).
    #[default]
    Claude,
    /// Codex CLI (`codex.exe`).
    Codex,
    /// GitHub Copilot CLI (`copilot.exe`).
    Copilot,
    /// Google Antigravity CLI (`agy.exe`).
    Antigravity,
    /// opencode (`opencode.exe`).
    Opencode,
}

/// Quantos agentes há (tamanho das listas por `Kind as usize`).
pub const COUNT: usize = Kind::ALL.len();

impl Kind {
    /// Todos, na ordem da tela.
    pub const ALL: [Kind; 5] = [Kind::Claude, Kind::Codex, Kind::Copilot, Kind::Antigravity, Kind::Opencode];
    /// Os atendidos dentro do WSL ([`wsl`]): os dois primeiros de [`Kind::ALL`] (as listas de lá usam o índice).
    pub const WSL: [Kind; 2] = [Kind::Claude, Kind::Codex];
    /// Um por pasta de skills: a do Codex (`~/.agents/skills`) é também a do Copilot, do Antigravity e do opencode.
    pub const SKILL_DIRS: [Kind; 2] = [Kind::Claude, Kind::Codex];

    /// Id na config e nos arquivos.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Claude => "claude",
            Kind::Codex => "codex",
            Kind::Copilot => "copilot",
            Kind::Antigravity => "antigravity",
            Kind::Opencode => "opencode",
        }
    }

    /// Nome na tela (nome próprio: igual em todo idioma).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Claude => "Claude Code",
            Kind::Codex => "Codex",
            Kind::Copilot => "Copilot CLI",
            Kind::Antigravity => "Antigravity",
            Kind::Opencode => "opencode",
        }
    }

    /// O exe dele no ambiente detectado.
    pub fn exe(self, env: &frog_devland_env::Env) -> Option<&Path> {
        match self {
            Kind::Claude => env.claude.as_deref(),
            Kind::Codex => env.codex.as_deref(),
            Kind::Copilot => env.copilot.as_deref(),
            Kind::Antigravity => env.antigravity.as_deref(),
            Kind::Opencode => env.opencode.as_deref(),
        }
    }

    /// Procura o exe agora. Bloqueia (disco, registro).
    pub fn detect(self) -> Option<PathBuf> {
        match self {
            Kind::Claude => frog_devland_env::claude_exe(),
            Kind::Codex => frog_devland_env::codex_exe(),
            Kind::Copilot => frog_devland_env::copilot_exe(),
            Kind::Antigravity => frog_devland_env::antigravity_exe(),
            Kind::Opencode => frog_devland_env::opencode_exe(),
        }
    }

    /// Pasta das skills do usuário (`home` = perfil): `~/.claude/skills` ou `~/.agents/skills`.
    pub fn skills_dir(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude").join("skills"),
            _ => home.join(".agents").join("skills"),
        }
    }

    /// Pasta de config do agente (as variáveis de cada um valem se forem caminho local).
    pub fn config_home(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude"),
            Kind::Codex => codex_home(home),
            Kind::Copilot => home_from(std::env::var_os("COPILOT_HOME"), home.join(".copilot")),
            Kind::Antigravity => home.join(".gemini").join("config"),
            Kind::Opencode => home_from(std::env::var_os("OPENCODE_CONFIG_DIR"), xdg("XDG_CONFIG_HOME", home.join(".config")).join("opencode")),
        }
    }

    /// Arquivo onde o `mcp add` do agente grava (o que recebe backup antes).
    pub fn mcp_config_file(self, home: &Path) -> PathBuf {
        match self {
            Kind::Claude => home.join(".claude.json"),
            Kind::Codex => self.config_home(home).join("config.toml"),
            Kind::Copilot => self.config_home(home).join("mcp-config.json"),
            Kind::Antigravity => self.config_home(home).join("mcp_config.json"),
            Kind::Opencode => self.config_home(home).join("opencode.json"),
        }
    }

    /// Todos os arquivos onde o `mcp add` pode gravar: o opencode usa o `.jsonc` ou os da subpasta `.opencode`, se a
    /// pessoa tiver.
    fn mcp_config_files(self, home: &Path) -> Vec<PathBuf> {
        let main = self.mcp_config_file(home);
        if self != Kind::Opencode {
            return vec![main];
        }
        let sub = self.config_home(home).join(".opencode").join("opencode.json");
        vec![main.with_extension("jsonc"), main, sub.with_extension("jsonc"), sub]
    }

    /// Variáveis que mudam a pasta de config do agente.
    fn home_vars(self) -> &'static [&'static str] {
        match self {
            Kind::Codex => &["CODEX_HOME"],
            Kind::Copilot => &["COPILOT_HOME"],
            Kind::Opencode => &["OPENCODE_CONFIG_DIR", "XDG_CONFIG_HOME"],
            _ => &[],
        }
    }
}

/// Pasta do Codex: o `CODEX_HOME`, se for caminho local absoluto (`frog_devland_env::local_path`), ou
/// `<home>\.codex`. A única leitura do `CODEX_HOME` no app.
pub fn codex_home(home: &Path) -> PathBuf {
    home_from(std::env::var_os("CODEX_HOME"), home.join(".codex"))
}

/// Pasta de dados do opencode (só para saber se ele já foi usado).
pub fn opencode_data(home: &Path) -> PathBuf {
    xdg("XDG_DATA_HOME", home.join(".local").join("share")).join("opencode")
}

fn xdg(var: &str, default: PathBuf) -> PathBuf {
    home_from(std::env::var_os(var), default)
}

/// A pasta da variável de ambiente, se for caminho local absoluto; senão, a padrão. Puro.
fn home_from(env: Option<std::ffi::OsString>, default: PathBuf) -> PathBuf {
    env.map(PathBuf::from).filter(|p| frog_devland_env::local_path(p)).unwrap_or(default)
}

/// `p` é um link simbólico (não seguido).
fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn link_err(p: &Path) -> String {
    fmt(t!("{}: é um link", "{}: is a link"), &[&p.display()])
}

/// Cópia do arquivo de config do agente antes da 1ª mudança nossa, na pasta do app
/// (`%LOCALAPPDATA%\<app>\backup\<agente>-<arquivo>`; com a pasta mudada por variável, também o hash do caminho): uma
/// vez só, guarda o original. Bloqueia.
fn backup_once(kind: Kind, home: &Path) -> Result<(), String> {
    let sub = |f: &Path| f.parent().and_then(Path::file_name).is_some_and(|d| d == ".opencode");
    let moved = kind.home_vars().iter().any(|v| std::env::var_os(v).is_some_and(|p| !p.is_empty()));
    kind.mcp_config_files(home).iter().try_for_each(|f| {
        let id = if sub(f) { "opencode-sub" } else { kind.id() };
        if moved { backup_as(f, &format!("{id}-{:016x}", text_hash(&f.to_string_lossy()))) } else { backup_as(f, id) }
    })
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
        Kind::Copilot => vec![s("mcp"), s("add"), s("--transport"), s("http")],
        Kind::Antigravity => vec![s("mcp"), s("add"), s("--type"), s("http")],
        Kind::Opencode => vec![s("mcp"), s("add"), s(name), s("--global"), s("--url"), s(url)],
    };
    if let Some(t) = token.filter(|t| !t.is_empty() && kind != Kind::Codex) {
        let sep = if kind == Kind::Opencode { "=" } else { ": " };
        a.extend([s("--header"), format!("Authorization{sep}Bearer {t}")]);
    }
    // Nestes, as opções vêm antes do nome.
    if matches!(kind, Kind::Copilot | Kind::Antigravity) {
        a.extend([s(name), s(url)]);
    }
    a
}

/// Argumentos do `<agente> mcp remove` (o registro antigo sai antes do novo: a porta pode ter mudado). O opencode não
/// tem esse comando ([`opencode_remove`]). Puro.
pub fn mcp_remove_args(kind: Kind, name: &str) -> Vec<String> {
    match kind {
        Kind::Claude => ["mcp", "remove", "--scope", "user", name].map(str::to_owned).to_vec(),
        _ => ["mcp", "remove", name].map(str::to_owned).to_vec(),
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
    // Pasta de config fora do disco local (rede): o app não a lê, então não teria como guardar a cópia.
    let remote = |v: &&&str| std::env::var_os(v).is_some_and(|p| !p.is_empty() && !frog_devland_env::local_path(Path::new(&p)));
    if let Some(v) = kind.home_vars().iter().find(remote) {
        return Err(fmt(t!("{} não aponta para uma pasta deste PC", "{} does not point to a folder on this PC"), &[v]));
    }
    // O original fica guardado antes de o CLI do agente mexer no arquivo.
    backup_once(kind, home)?;
    let limit = Some(std::time::Duration::from_secs(60));
    let (remove, add) = (mcp_remove_args(kind, name), mcp_add_args(kind, name, url, token));
    // No opencode o `add` já troca o que havia.
    if kind != Kind::Opencode {
        let _ = output_timeout(exe, &remove.iter().map(String::as_str).collect::<Vec<_>>(), 64 * 1024, limit);
    }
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

/// Tira o MCP `name` do agente pelo CLI (`mcp remove`; no opencode, direto no arquivo, sem precisar do exe), com a
/// cópia única antes. Erro = não saiu (talvez não estivesse lá). Bloqueia.
pub fn unregister_mcp(kind: Kind, exe: Option<&Path>, home: &Path, name: &str) -> Result<(), String> {
    if !mcp_name_ok(name) {
        return Err(t!("nome do MCP inválido", "invalid MCP name").into());
    }
    backup_once(kind, home)?;
    if kind == Kind::Opencode {
        // Um arquivo que não dá para mudar não segura os outros.
        let errs: Vec<String> = kind.mcp_config_files(home).iter().filter_map(|f| opencode_remove(f, name).err()).collect();
        return if errs.is_empty() { Ok(()) } else { Err(errs.join("; ")) };
    }
    let Some(exe) = exe else {
        return Err(fmt(t!("o programa não foi encontrado: apague \"{}\" de {} à mão", "the program was not found: delete \"{}\" from {} by hand"), &[&name, &kind.mcp_config_file(home).display()]));
    };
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
    kind.mcp_config_files(home).iter().any(|f| std::fs::read_to_string(f).is_ok_and(|t| registered_in(kind, &t, name)))
}

/// O texto do arquivo do agente ([`Kind::mcp_config_file`]) tem o servidor `name`. Heurística sem parse:
/// `"<name>"` nos que usam JSON; a tabela `[mcp_servers.<name>]` no TOML do Codex. Puro.
pub fn registered_in(kind: Kind, text: &str, name: &str) -> bool {
    match kind {
        Kind::Codex => text.contains(&format!("mcp_servers.{name}]")) || text.contains(&format!("mcp_servers.\"{name}\"]")),
        _ => text.contains(&format!("\"{name}\"")),
    }
}

/// Tira `mcp.servers.<name>` (ou `mcp.<name>`, das versões antigas) do arquivo do opencode, e só isso. Com comentários o arquivo não é regravado: o
/// erro diz o que apagar. Recusa link. Bloqueia.
fn opencode_remove(path: &Path, name: &str) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) if registered_in(Kind::Opencode, &t, name) => t,
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if is_link(path) {
        return Err(link_err(path));
    }
    let by_hand = |_| fmt(t!("{} tem comentários: apague \"{}\" de mcp.servers à mão", "{} has comments: delete \"{}\" from mcp.servers by hand"), &[&path.display(), &name]);
    let Some(new) = without_opencode_server(&text, name).map_err(by_hand)? else { return Ok(()) };
    let tmp = path.with_extension("frog-devland.tmp");
    // O temporário tem a config inteira da pessoa: não fica para trás se algo falhar.
    std::fs::write(&tmp, &new).and_then(|()| std::fs::rename(&tmp, path)).inspect_err(|_| drop(std::fs::remove_file(&tmp))).map_err(|e| format!("{}: {e}", path.display()))
}

/// Puro: o JSON do opencode sem o servidor `name` (`None` = não havia).
fn without_opencode_server(text: &str, name: &str) -> Result<Option<String>, serde_json::Error> {
    let mut v: serde_json::Value = serde_json::from_str(text)?;
    let mut take = |at: &str| v.pointer_mut(at).and_then(serde_json::Value::as_object_mut).is_some_and(|m| m.shift_remove(name).is_some());
    let gone = take("/mcp/servers") | take("/mcp");
    gone.then(|| serde_json::to_string_pretty(&v).map(|s| s + "\n")).transpose()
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
        std::fs::rename(&tmp, path).inspect_err(|_| drop(std::fs::remove_file(&tmp))).map_err(|e| e.to_string())?;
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

/// Id de sessão aceito para retomar (vira argumento): 8–64 de hex e `-`, sem `-` no início.
pub fn session_id_ok(id: &str) -> bool {
    (8..=64).contains(&id.len()) && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Id de sessão do agente `kind`: o do opencode é `ses_` + letras e números; os outros, [`session_id_ok`]. Puro.
pub fn session_id_of(kind: Kind, id: &str) -> bool {
    match kind {
        Kind::Opencode => id.len() <= 64 && id.strip_prefix("ses_").is_some_and(|r| r.len() >= 8 && r.bytes().all(|b| b.is_ascii_alphanumeric())),
        _ => session_id_ok(id),
    }
}

/// Id de sessão de qualquer agente (as fixadas não dizem de qual são). Puro.
pub fn session_id_any(id: &str) -> bool {
    Kind::ALL.into_iter().any(|k| session_id_of(k, id))
}

/// A opção do Claude Code que dá nome à sessão (desde a 2.1.76).
pub(crate) const NAME_FLAG: &str = "--name";

/// O Claude Code `exe` aceita [`NAME_FLAG`]? Uma opção desconhecida o faria sair sem abrir a sessão; na dúvida, `false`.
/// Roda `--help` (dezenas de ms, até 5 s): fora da UI.
pub fn takes_name(exe: &Path) -> bool {
    frog_devland_win::launch::output_timeout(exe, &["--help"], 256 * 1024, Some(std::time::Duration::from_secs(5)))
        .is_ok_and(|(ok, out, _)| ok && String::from_utf8_lossy(&out).contains(NAME_FLAG))
}

/// Argumentos para retomar a sessão `id` (já validado). Puro.
/// `name` = nome novo da sessão (só o Claude Code aceita ao retomar).
pub fn resume_args(kind: Kind, id: &str, name: Option<&str>) -> Vec<String> {
    match kind {
        Kind::Claude => ["--resume", id].into_iter().chain(name.into_iter().flat_map(|n| [NAME_FLAG, n])).map(str::to_owned).collect(),
        Kind::Codex => vec!["resume".into(), id.into()],
        Kind::Copilot => vec![format!("--resume={id}")],
        Kind::Antigravity => vec!["--conversation".into(), id.into()],
        Kind::Opencode => vec!["--session".into(), id.into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Na dúvida, sem o nome: a opção desconhecida impediria a sessão de abrir.
    #[test]
    fn programa_sem_a_opcao_nao_recebe_o_nome() {
        let system = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
        assert!(!takes_name(&system.join("where.exe")));
        assert!(!takes_name(&system.join("nao-existe.exe")));
    }

    #[test]
    fn mcp_args_per_agent() {
        let url = "http://127.0.0.1:7457/mcp";
        assert_eq!(mcp_add_args(Kind::Claude, "frog-devland", url, None), ["mcp", "add", "--transport", "http", "--scope", "user", "frog-devland", url]);
        let with_token = mcp_add_args(Kind::Claude, "frog-devland", url, Some("abc"));
        assert_eq!(with_token[with_token.len() - 2..], ["--header", "Authorization: Bearer abc"]);
        assert_eq!(mcp_add_args(Kind::Codex, "frog-devland", url, Some("abc")), ["mcp", "add", "frog-devland", "--url", url], "Codex: token vai no config.toml");
        assert_eq!(mcp_add_args(Kind::Copilot, "frog-devland", url, Some("abc")), ["mcp", "add", "--transport", "http", "--header", "Authorization: Bearer abc", "frog-devland", url]);
        assert_eq!(mcp_add_args(Kind::Antigravity, "frog-devland", url, None), ["mcp", "add", "--type", "http", "frog-devland", url]);
        assert_eq!(mcp_add_args(Kind::Opencode, "frog-devland", url, Some("abc")), ["mcp", "add", "frog-devland", "--global", "--url", url, "--header", "Authorization=Bearer abc"]);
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
    fn kinds_index_and_share_the_skills_folder() {
        assert!(Kind::ALL.iter().enumerate().all(|(i, k)| *k as usize == i) && Kind::ALL[..2] == Kind::WSL);
        let home = Path::new(r"C:\Users\eu");
        for k in Kind::ALL {
            assert_eq!(Kind::SKILL_DIRS.iter().filter(|d| d.skills_dir(home) == k.skills_dir(home)).count(), 1, "{k:?}");
        }
    }

    #[test]
    fn opencode_server_leaves_only_ours_out() {
        let cfg = r#"{"theme":"x","mcp":{"servers":{"outro":{"type":"local"},"frog-devland":{"type":"remote","url":"u"}}},"a":1}"#;
        let out = without_opencode_server(cfg, "frog-devland").unwrap().unwrap();
        assert!(!out.contains("frog-devland") && out.contains("outro"), "{out}");
        assert!(out.find("theme") < out.find("mcp") && out.find("mcp") < out.find("\"a\""), "mesma ordem: {out}");
        assert_eq!(without_opencode_server("{}", "frog-devland").unwrap(), None);
        assert!(!without_opencode_server(r#"{"mcp":{"frog-devland":{}}}"#, "frog-devland").unwrap().unwrap().contains("frog"), "formato antigo");
        // Com comentários: nada é gravado e o erro diz o que fazer.
        let dir = std::env::temp_dir().join(format!("agents-opencode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (f, text) = (dir.join("opencode.jsonc"), "{ // meu\n \"mcp\": {\"servers\": {\"frog-devland\": {}}} }");
        std::fs::write(&f, text).unwrap();
        assert!(opencode_remove(&f, "frog-devland").unwrap_err().contains("mcp.servers"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
        assert_eq!(opencode_remove(&dir.join("nao-ha.json"), "frog-devland"), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Registrar, trocar e remover com o CLI de verdade: `AGENT_KIND`, `AGENT_EXE` e um perfil descartável no
    /// `USERPROFILE`/`LOCALAPPDATA`. `cargo test -p agents -- --ignored`.
    #[test]
    #[ignore = "precisa do CLI e de um perfil descartável"]
    fn live_register_cycle() {
        let env = |k: &str| std::env::var(k).unwrap();
        let kind = Kind::ALL.into_iter().find(|k| k.id() == env("AGENT_KIND")).unwrap();
        let (exe, home) = (PathBuf::from(env("AGENT_EXE")), PathBuf::from(env("USERPROFILE")));
        assert!(home.to_string_lossy().contains("scratchpad") && frog_devland_win::app::local_dir().unwrap().starts_with(&home), "perfil descartável");
        for port in [7457, 7459] {
            register_mcp(kind, &exe, &home, "frog-devland-live", &format!("http://127.0.0.1:{port}/mcp"), Some("abc")).unwrap();
            let text: String = kind.mcp_config_files(&home).iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
            assert!(is_registered(kind, &home, "frog-devland-live") && text.contains(&port.to_string()) && text.contains("Bearer abc"), "{text}");
        }
        unregister_mcp(kind, Some(&exe), &home, "frog-devland-live").unwrap();
        assert!(!is_registered(kind, &home, "frog-devland-live"));
    }

    #[test]
    fn codex_home_only_from_a_local_absolute_path() {
        let home = Path::new(r"C:\Users\eu");
        let from = |v: &str| home_from(Some(v.into()), home.join(".codex"));
        assert_eq!(from(r"D:\codex"), PathBuf::from(r"D:\codex"));
        assert_eq!(from(r"\\servidor\x\.codex"), home.join(".codex"), "UNC");
        assert_eq!(from(r"C:\Users\..\x"), home.join(".codex"), "..");
        assert_eq!(from("relativo"), home.join(".codex"));
        assert_eq!(home_from(None, home.join(".codex")), home.join(".codex"));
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
        let ses = "ses_d5f979e05ffeeietfY2UpHGoLg";
        assert!(session_id_of(Kind::Opencode, ses) && !session_id_of(Kind::Claude, ses) && session_id_any(ses) && session_id_any("0b1c2d3e-aaaa"));
        assert!(!session_id_of(Kind::Opencode, "ses_abcdefgh --x") && !session_id_any("ses_") && !session_id_any("--version1"));
        assert_eq!(resume_args(Kind::Copilot, "0b1c2d3e", Some("x")), ["--resume=0b1c2d3e"]);
        assert_eq!(resume_args(Kind::Codex, "0b1c2d3e", None), ["resume", "0b1c2d3e"]);
        assert_eq!(resume_args(Kind::Claude, "0b1c2d3e", None), ["--resume", "0b1c2d3e"]);
        assert_eq!(resume_args(Kind::Claude, "0b1c2d3e", Some("Pix e cartão")), ["--resume", "0b1c2d3e", "--name", "Pix e cartão"]);
    }
}
