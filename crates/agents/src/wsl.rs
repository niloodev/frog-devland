//! O agente dentro do WSL: a ponte (`frog-mcp-bridge.exe`, stdio pelo interop) registrada no `mcp add` de lá.
//! Uma sondagem ([`probe`]) acha agentes, arquivos de config e o caminho da ponte na distro. Nada liga o WSL:
//! [`Distro::running`] é conferido antes de cada comando e de cada acesso à pasta. Bloqueia: fora da UI.
use crate::{Kind, backup_as, mcp_name_ok, mcp_remove_args};
use base64::Engine;
use frog_devland_i18n::{fmt, t};
use frog_devland_win::launch::output_timeout;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Exe da ponte, ao lado do app.
pub const BRIDGE: &str = "frog-mcp-bridge.exe";
/// Marca das nossas linhas na saída (o shell de login pode imprimir avisos antes).
const MARK: &str = "frog:";
const PROBE_LIMIT: Duration = Duration::from_secs(20);
/// Com o `.bashrc` da pessoa junto (há os que levam mais de 40 s).
const SLOW_LIMIT: Duration = Duration::from_secs(90);
const RUN_LIMIT: Duration = Duration::from_secs(120);

/// Uma distro: o `wsl.exe`, o nome (validado por quem montou) e a pasta do usuário pelo `\\wsl.localhost`.
#[derive(Debug, Clone)]
pub struct Distro {
    /// `wsl.exe` (caminho absoluto).
    pub wsl: PathBuf,
    /// Nome.
    pub name: String,
    /// `~` do usuário padrão, em UNC.
    pub home: PathBuf,
    /// Está rodando agora? (não liga nada).
    pub running: fn(&str) -> bool,
}

/// O que a distro respondeu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// Agente instalado lá (caminho Linux), por `Kind as usize`.
    pub exe: [Option<String>; 2],
    /// Arquivo do `mcp add` de cada um, em UNC (com o `CLAUDE_CONFIG_DIR` e o `CODEX_HOME` de lá).
    config: [PathBuf; 2],
    /// A ponte vista de lá (`wslpath`); `None` = a unidade do app não está montada na distro.
    bridge: Option<String>,
    /// Alguma variável de pasta de config está no `.bashrc`: os comandos precisam do shell interativo.
    env: bool,
}

/// O servidor registrado com o nosso nome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// Nenhum.
    Missing,
    /// A ponte (em qualquer pasta): comando e argumentos.
    Bridge(Vec<String>),
    /// De outra origem (HTTP, outro programa): nunca é trocado nem removido.
    Other,
}

/// Aspas simples do `sh` (nada é expandido dentro). `None` com aspas, barra invertida ou controle. Puro.
fn quote(s: &str) -> Option<String> {
    (!s.chars().any(|c| c.is_control() || matches!(c, '\'' | '"' | '\\'))).then(|| format!("'{s}'"))
}

fn line_of(words: &[String]) -> Result<String, String> {
    let q: Option<Vec<String>> = words.iter().map(|w| quote(w)).collect();
    Ok(q.ok_or(t!("caminho com aspas não é aceito", "a path with quotes isn't accepted"))?.join(" "))
}

/// Texto que veio da distro, pronto para a tela: sem cor ANSI, controle nem marca de direção. Puro.
fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.next_if_eq(&'[').is_some() {
                while it.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
            }
        } else if !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}') {
            out.push(c);
        }
    }
    out.trim().chars().take(200).collect()
}

/// Saída do `wsl.exe`: UTF-8 da distro, ou UTF-16 quando é ele mesmo quem reclama. Puro.
fn decode(b: &[u8]) -> String {
    if b.contains(&0) {
        return String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
    }
    String::from_utf8_lossy(b).into_owned()
}

fn off() -> String {
    t!("a distro está desligada", "the distro is off").to_owned()
}

/// `script` num bash de login, sem o shell do meio do `wsl.exe`. `rc` = interativo, com o `.bashrc` (lento).
fn bash(d: &Distro, rc: bool, script: &str, limit: Duration) -> Result<(bool, String, String), String> {
    if !(d.running)(&d.name) {
        return Err(off());
    }
    output_timeout(&d.wsl, &["-d", &d.name, "--exec", "bash", if rc { "-lic" } else { "-lc" }, script], 64 * 1024, Some(limit)).map(|(ok, o, e)| (ok, decode(&o), decode(&e))).map_err(|e| e.to_string())
}

/// Última linha com algo dito (o motivo de uma falha).
fn reason(out: &str, err: &str) -> String {
    let last = |s: &str| s.lines().rev().map(clean).find(|l| !l.is_empty());
    last(err).or_else(|| last(out)).unwrap_or_else(|| t!("a distro recusou, sem dizer o motivo", "the distro refused without a reason").into())
}

/// A ponte ao lado do app e os argumentos dela (`--instance` na de teste).
fn bridge_here() -> Result<(PathBuf, Vec<String>), String> {
    let exe = frog_devland_win::app::exe().map_err(|e| e.to_string())?.with_file_name(BRIDGE);
    if !exe.is_file() {
        return Err(fmt(t!("{} não encontrado ao lado do Frog Devland", "{} not found next to Frog Devland"), &[&BRIDGE]));
    }
    Ok((exe, frog_devland_win::app::instance().map(|n| vec!["--instance".to_owned(), n.to_owned()]).unwrap_or_default()))
}

/// `$(…)` com o caminho de `k` nas pastas de sempre (a do nvm só entra no PATH pelo `.bashrc`); vazio = não está
/// nelas. Sem `;` nem aspas duplas, que o Windows Terminal e o `wsl.exe` não passam bem. Puro.
fn known(k: &str) -> String {
    let dirs = ["/usr/bin", "/usr/local/bin", "$HOME/.npm-global/bin", "$HOME/.bun/bin", "$HOME/.volta/bin", "$HOME/.local/share/pnpm", "$HOME/.claude/local", "$HOME/.nvm/versions/node/*/bin", "$HOME/.local/bin"];
    format!("$(ls -dU {} 2>/dev/null | tail -n1)", dirs.map(|d| format!("{d}/{k}")).join(" "))
}

/// Script do `bash -lc` que retoma a sessão `id` (validado por quem chama): direto pelo caminho conhecido, ou pelo
/// shell interativo se o agente só existe no PATH dele. `name` (texto livre) vai em base64 e só volta a ser texto
/// dentro de uma variável: nunca é lido como comando. Sem `--name` no agente (ou sem `base64`), retoma sem o nome. Puro.
pub fn resume_script(kind: Kind, id: &str, name: Option<&str>) -> String {
    let (k, args) = (kind.id(), crate::resume_args(kind, id, None).join(" "));
    let run = |exe: &str| match name.filter(|_| kind == Kind::Claude) {
        // Sem `IFS` nem glob (`set -f`), `$n` sem aspas é um argumento só, como está; vazio, somem os dois. Lido no
        // shell que vai usar: um `n` do `.bashrc` não o troca.
        Some(n) => format!(
            "IFS= && n=$({exe} --help | grep -qe {NAME_FLAG} && base64 -d<<<{} || :) && set -f && exec {exe} {args} ${{n:+{NAME_FLAG}}} $n",
            base64::engine::general_purpose::STANDARD.encode(n),
            NAME_FLAG = crate::NAME_FLAG
        ),
        None => format!("exec {exe} {args}"),
    };
    format!("p={} && [[ -n $p ]] && PATH=${{p%/*}}:$PATH && {} || exec bash -lic '{}'", known(k), run("$p"), run(k))
}

/// Script da sondagem: uma linha `frog:<campo>=<valor>` por resposta. `bridge` = `C:/…` já entre aspas. Puro.
fn probe_script(bridge: &str) -> String {
    // Sem `IFS`, uma variável sem aspas não é dividida (aspas duplas não passam bem pelo `wsl.exe`).
    let mut s = String::from("IFS=; ");
    for k in Kind::WSL.map(Kind::id) {
        s.push_str(&format!("p={}; [[ -n $p ]] || p=$(type -P {k}); echo {MARK}{k}=$p; [[ -n $p ]] && echo {MARK}{k}-win=$(wslpath -w $(readlink -f $p)); ", known(k)));
    }
    s.push_str(&format!("echo {MARK}claude-dir=$CLAUDE_CONFIG_DIR; echo {MARK}codex-dir=$CODEX_HOME; grep -qs -e CODEX_HOME -e CLAUDE_CONFIG_DIR ~/.bashrc && echo {MARK}env=1; echo {MARK}bridge=$(wslpath -u {bridge}); echo {MARK}end="));
    s
}

/// Caminho Linux que pode virar UNC: absoluto, sem `..`, barra invertida, `:` nem controle. Puro.
fn linux_dir(p: &str) -> Option<&str> {
    (p.starts_with('/') && p.len() <= 512 && !p.split('/').any(|c| c == "..") && !p.chars().any(|c| c.is_control() || matches!(c, '\\' | ':'))).then_some(p)
}

/// Lê a resposta da sondagem. `None` sem a linha final (o shell morreu ou virou outro). Puro.
fn parse_probe(out: &str, distro: &str, home: &Path) -> Option<Probe> {
    let f: BTreeMap<&str, &str> = out.lines().filter_map(|l| l.trim().strip_prefix(MARK)?.split_once('=')).map(|(k, v)| (k, v.trim())).collect();
    f.contains_key("end").then_some(())?;
    let get = |k: &str| f.get(k).copied().filter(|v| !v.is_empty());
    let exe = Kind::WSL.map(|k| {
        // O do Windows (pelo PATH do interop, ou um link para ele) não conta: gravaria na config de lá.
        let windows = get(&format!("{}-win", k.id())).is_some_and(|w| w.as_bytes().get(1) == Some(&b':'));
        get(k.id()).filter(|p| p.starts_with('/') && !p.starts_with("/mnt/") && !windows && quote(p).is_some()).map(str::to_owned)
    });
    let unc = |p: &str| PathBuf::from(format!(r"\\wsl.localhost\{distro}{}", p.replace('/', "\\")));
    let dir = |k: &str| get(k).and_then(linux_dir).map(unc);
    Some(Probe {
        exe,
        config: [dir("claude-dir").unwrap_or_else(|| home.to_owned()).join(".claude.json"), dir("codex-dir").unwrap_or_else(|| home.join(".codex")).join("config.toml")],
        bridge: get("bridge").filter(|b| b.starts_with('/') && b.ends_with(BRIDGE) && quote(b).is_some()).map(str::to_owned),
        env: get("env").is_some(),
    })
}

/// Sonda a distro (um bash só). Só repete com o `.bashrc` (lento) se nenhum agente apareceu, ou se ele muda a
/// pasta de config de algum. Erro = desligada, sem bash, ou não respondeu a tempo.
pub fn probe(d: &Distro) -> Result<Probe, String> {
    // Sem a ponte (ou com aspas no caminho), a sondagem segue: quem registra diz o motivo.
    let bridge = bridge_here().ok().and_then(|(p, _)| quote(&p.to_string_lossy().replace('\\', "/"))).unwrap_or_else(|| "''".into());
    let ask = |rc, limit| {
        let (_, out, err) = bash(d, rc, &probe_script(&bridge), limit)?;
        parse_probe(&out, &d.name, &d.home).ok_or_else(|| reason("", &err))
    };
    let p = ask(false, PROBE_LIMIT)?;
    if p.env || p.exe == [None, None] { ask(true, SLOW_LIMIT) } else { Ok(p) }
}

/// Texto de um arquivo da distro; `None` = não existe. Um link que não abre ou falta de resposta é erro.
fn read(d: &Distro, p: &Path) -> Result<Option<String>, String> {
    if !(d.running)(&d.name) {
        return Err(off());
    }
    let err = |e: std::io::Error| format!("{}: {e}", p.display());
    match std::fs::symlink_metadata(p) {
        Ok(_) => std::fs::read_to_string(p).map(Some).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && d.home.is_dir() => Ok(None),
        Err(e) => Err(err(e)),
    }
}

#[derive(serde::Deserialize)]
struct Server {
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
}

/// O servidor `name` no texto do arquivo do agente. Puro.
fn entry_in(kind: Kind, text: &str, name: &str) -> Result<Entry, String> {
    #[derive(serde::Deserialize)]
    struct Json {
        #[serde(default, rename = "mcpServers")]
        servers: BTreeMap<String, Server>,
    }
    let server = match kind {
        Kind::Claude | Kind::Copilot | Kind::Antigravity | Kind::Opencode => serde_json::from_str::<Json>(text).map_err(|e| e.to_string())?.servers.remove(name),
        Kind::Codex => {
            let doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
            doc.get("mcp_servers").and_then(|s| s.get(name)).map(|s| Server {
                command: s.get("command").and_then(toml_edit::Item::as_str).map(str::to_owned),
                args: s.get("args").and_then(toml_edit::Item::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
            })
        }
    };
    Ok(match server {
        None => Entry::Missing,
        Some(Server { command: Some(c), args }) if c.rsplit('/').next() == Some(BRIDGE) => Entry::Bridge(std::iter::once(c).chain(args).collect()),
        Some(_) => Entry::Other,
    })
}

/// O que há com o nome `name` no agente da distro. Lê só o arquivo.
pub fn entry(d: &Distro, p: &Probe, kind: Kind, name: &str) -> Result<Entry, String> {
    read(d, &p.config[kind as usize])?.map_or(Ok(Entry::Missing), |t| entry_in(kind, &t, name))
}

/// Argumentos do `<agente> mcp add` com a ponte (stdio). Puro.
fn add_args(kind: Kind, name: &str, bridge: &[String]) -> Vec<String> {
    let mut a: Vec<String> = match kind {
        Kind::Claude => ["mcp", "add", "--scope", "user", name, "--"].map(str::to_owned).to_vec(),
        _ => ["mcp", "add", name, "--"].map(str::to_owned).to_vec(),
    };
    a.extend_from_slice(bridge);
    a
}

/// A linha do CLI, com a pasta dele na frente do PATH (o `node` do nvm mora junto do agente).
fn agent_line(exe: &str, args: Vec<String>) -> Result<String, String> {
    let dir = exe.rsplit_once('/').map_or("/usr/bin", |(d, _)| d).to_owned();
    Ok(format!("PATH={}:$PATH {}", line_of(&[dir])?, line_of(&std::iter::once(exe.to_owned()).chain(args).collect::<Vec<_>>())?))
}

fn exe_of(p: &Probe, kind: Kind) -> Result<&str, String> {
    p.exe[kind as usize].as_deref().ok_or_else(|| fmt(t!("{} não encontrado na distro", "{} not found in the distro"), &[&kind.name()]))
}

fn backup(d: &Distro, p: &Probe, kind: Kind) -> Result<(), String> {
    // `read` separa "não existe" de "não deu para ler": sem cópia, nada é mudado.
    match read(d, &p.config[kind as usize])? {
        Some(_) => backup_as(&p.config[kind as usize], &format!("{}-wsl-{}", kind.id(), d.name)),
        None => Ok(()),
    }
}

/// Registra a ponte no agente da distro. Antes de mexer: recusa um servidor de outra origem com o mesmo nome,
/// abre a ponte lá para provar que funciona e copia o arquivo. Se o `add` falhar, a ponte anterior volta.
pub fn register(d: &Distro, p: &Probe, kind: Kind, name: &str) -> Result<(), String> {
    if !mcp_name_ok(name) {
        return Err(t!("nome do MCP inválido", "invalid MCP name").into());
    }
    let exe = exe_of(p, kind)?;
    let (_, args) = bridge_here()?;
    let path = p.bridge.clone().ok_or(t!("a unidade do Frog Devland não aparece dentro da distro (automount do WSL)", "the Frog Devland drive isn't visible inside the distro (WSL automount)"))?;
    let new: Vec<String> = std::iter::once(path).chain(args).collect();
    let old = match entry(d, p, kind, name)? {
        Entry::Other => return Err(fmt(t!("já existe um servidor \"{}\" que não é a ponte: tire ou renomeie o seu", "there is already a \"{}\" server that isn't the bridge: remove or rename yours"), &[&name])),
        Entry::Bridge(b) if b == new => return Ok(()),
        Entry::Bridge(b) => Some(b),
        Entry::Missing => None,
    };
    let (remove, add) = (agent_line(exe, mcp_remove_args(kind, name))?, agent_line(exe, add_args(kind, name, &new))?);
    // Sem nada na entrada a ponte só lê a config e sai com 0.
    let (ok, out, err) = bash(d, false, &format!("{} </dev/null", line_of(&new)?), PROBE_LIMIT)?;
    if !ok {
        return Err(fmt(t!("a ponte não abre dentro da distro (interop do WSL?): {}", "the bridge doesn't run inside the distro (WSL interop?): {}"), &[&reason(&out, &err)]));
    }
    backup(d, p, kind)?;
    let first = if old.is_some() { format!("{remove} >/dev/null 2>&1; ") } else { String::new() };
    let e = match bash(d, p.env, &format!("{first}{add}"), RUN_LIMIT) {
        Ok((true, ..)) => return Ok(()),
        Ok((_, out, err)) => reason(&out, &err),
        Err(e) => e,
    };
    if let Some(old) = old
        && !matches!(entry(d, p, kind, name), Ok(Entry::Bridge(_)))
        && !matches!(bash(d, p.env, &agent_line(exe, add_args(kind, name, &old))?, RUN_LIMIT), Ok((true, ..)))
    {
        return Err(fmt(t!("{} (e o registro anterior não voltou: registre de novo)", "{} (and the previous entry didn't come back: register again)"), &[&e]));
    }
    Err(e)
}

/// Tira a ponte do agente da distro. `Ok(false)` = não havia (um servidor de outra origem fica).
pub fn unregister(d: &Distro, p: &Probe, kind: Kind, name: &str) -> Result<bool, String> {
    if !mcp_name_ok(name) || !matches!(entry(d, p, kind, name)?, Entry::Bridge(_)) {
        return Ok(false);
    }
    backup(d, p, kind)?;
    match bash(d, p.env, &agent_line(exe_of(p, kind)?, mcp_remove_args(kind, name))?, RUN_LIMIT)? {
        (true, ..) => Ok(true),
        (_, out, err) => Err(reason(&out, &err)),
    }
}

/// App noutra pasta: a ponte já registrada passa a apontar para a de agora (nada novo é registrado). Só sonda
/// a distro se o arquivo padrão de algum agente tem uma ponte diferente da esperada. `Ok(true)` = trocou.
pub fn follow_app(d: &Distro, name: &str) -> Result<bool, String> {
    let (exe, args) = bridge_here()?;
    let guess: Vec<String> = frog_devland_win::launch::mnt_path(&exe).into_iter().chain(args).collect();
    let file = |k| if k == Kind::Claude { d.home.join(".claude.json") } else { d.home.join(".codex").join("config.toml") };
    let moved = |k: &Kind| matches!(read(d, &file(*k)).ok().flatten().and_then(|t| entry_in(*k, &t, name).ok()), Some(Entry::Bridge(b)) if b != guess);
    let kinds: Vec<Kind> = Kind::WSL.into_iter().filter(moved).collect();
    if kinds.is_empty() {
        return Ok(false);
    }
    let p = probe(d)?;
    // Um agente que falha não segura o outro.
    let errors: Vec<String> = kinds.into_iter().filter_map(|k| register(d, &p, k, name).err().map(|e| format!("{}: {e}", k.name()))).collect();
    if errors.is_empty() { Ok(true) } else { Err(errors.join(" | ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = r"\\wsl.localhost\Ubuntu\home\dev";

    #[test]
    fn probe_finds_only_the_linux_agent() {
        let p = |s: &str| parse_probe(s, "Ubuntu", Path::new(HOME));
        let ok = "Welcome to Ubuntu\nfrog:claude=/home/dev/.local/bin/claude\nfrog:claude-win=\\\\wsl.localhost\\Ubuntu\\home\\dev\\x\nfrog:codex=/c/npm/codex\nfrog:codex-win=C:\\npm\\codex\nfrog:claude-dir=\nfrog:codex-dir=/home/dev/cx\nfrog:bridge=/c/Program Files/f/frog-mcp-bridge.exe\nfrog:end=\n";
        let r = p(ok).unwrap();
        assert_eq!(r.exe, [Some("/home/dev/.local/bin/claude".into()), None], "o do Windows não conta, em qualquer raiz do automount");
        assert_eq!(r.config, [PathBuf::from(HOME).join(".claude.json"), PathBuf::from(r"\\wsl.localhost\Ubuntu\home\dev\cx\config.toml")]);
        assert_eq!(r.bridge.as_deref(), Some("/c/Program Files/f/frog-mcp-bridge.exe"));
        assert!(p("frog:claude=/usr/bin/claude\n").is_none(), "sem a linha final: não respondeu");
        let r = p("frog:claude=/home/a'b/claude\nfrog:codex=/mnt/c/npm/codex\nfrog:claude-dir=/a/../b\nfrog:bridge=\nfrog:end=").unwrap();
        assert_eq!((r.exe, r.bridge), ([None, None], None));
        assert_eq!(r.config[0], PathBuf::from(HOME).join(".claude.json"), "pasta com `..` é ignorada");
    }

    #[test]
    fn args_and_quotes() {
        let named = resume_script(Kind::Claude, "0123abcd", Some("$(rm -rf ~) * 'x' ção"));
        assert!(!named.contains([';', '"']) && !named.contains("rm -rf") && named.contains("exec $p --resume 0123abcd ${n:+--name} $n ||") && named.ends_with("exec claude --resume 0123abcd ${n:+--name} $n'"), "{named}");
        assert_eq!(resume_script(Kind::Codex, "0123abcd", Some("x")), resume_script(Kind::Codex, "0123abcd", None));
        let r = resume_script(Kind::Codex, "0123abcd", None);
        assert!(r.contains(".nvm/versions/node/*/bin/codex") && r.ends_with("'exec codex resume 0123abcd'") && !r.contains([';', '"']), "o Windows Terminal recusa ; e aspas: {r}");
        assert_eq!(agent_line("/home/a b/claude", vec!["mcp".into()]).as_deref(), Ok("PATH='/home/a b':$PATH '/home/a b/claude' 'mcp'"));
        let b = ["/mnt/c/Program Files/frog/frog-mcp-bridge.exe".to_owned()];
        assert_eq!(add_args(Kind::Claude, "frog-devland", &b)[..6], ["mcp", "add", "--scope", "user", "frog-devland", "--"]);
        assert_eq!(add_args(Kind::Codex, "frog-devland", &b), ["mcp", "add", "frog-devland", "--", b[0].as_str()]);
        assert_eq!(quote("/mnt/c/a b/$x").as_deref(), Some("'/mnt/c/a b/$x'"));
        assert!(quote("a'b").is_none() && quote("a\"b").is_none() && quote("a\\b").is_none() && quote("a\nb").is_none());
    }

    #[test]
    fn only_our_bridge_counts() {
        let json = r#"{"mcpServers":{"a":{"type":"stdio","command":"/mnt/c/old/frog-mcp-bridge.exe","args":["--instance","dev"]},"b":{"type":"http","url":"http://a"},"c":{"command":"node"}},"projects":{}}"#;
        let e = |n: &str| entry_in(Kind::Claude, json, n).unwrap();
        assert_eq!(e("a"), Entry::Bridge(vec!["/mnt/c/old/frog-mcp-bridge.exe".into(), "--instance".into(), "dev".into()]));
        assert_eq!((e("b"), e("c"), e("d")), (Entry::Other, Entry::Other, Entry::Missing));
        let toml = "[mcp_servers.a]\ncommand = \"/mnt/c/a/frog-mcp-bridge.exe\"\n[mcp_servers.b]\nurl = \"http://x\"\n";
        assert_eq!(entry_in(Kind::Codex, toml, "a"), Ok(Entry::Bridge(vec!["/mnt/c/a/frog-mcp-bridge.exe".into()])));
        assert_eq!((entry_in(Kind::Codex, toml, "b"), entry_in(Kind::Codex, "", "b")), (Ok(Entry::Other), Ok(Entry::Missing)));
        assert!(entry_in(Kind::Codex, "lixo =", "a").is_err() && entry_in(Kind::Claude, "{", "a").is_err(), "ilegível não é \"não há\"");
    }

    #[test]
    fn distro_text_is_cleaned() {
        assert_eq!(clean("\u{1b}[31mErro\u{1b}[0m: \u{202e}x\u{7}"), "Erro: x");
        assert_eq!(decode(&"não".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()), "não");
    }

    #[test]
    fn a_stopped_distro_is_never_touched() {
        // `wsl` inexistente: se algo rodasse, o erro seria outro.
        let d = Distro { wsl: r"C:\nao-existe\wsl.exe".into(), name: "Ubuntu".into(), home: HOME.into(), running: |_| false };
        assert_eq!(probe(&d).unwrap_err(), off());
        assert_eq!(read(&d, &d.home.join("x")).unwrap_err(), off());
    }
}
