//! Aba Projetos: pastas de desenvolvimento do Windows e do WSL. Lista só diretórios, numa thread curta,
//! ao abrir a aba, navegar ou atualizar (sem watcher). O lado WSL só é lido com o WSL ligado
//! (tocar `\\wsl.localhost` ligaria a distro).
use crate::actions;
use frog_devland_i18n::t;
use iced::Task;
use std::path::PathBuf;

/// Pastas listadas no máximo.
const MAX_ENTRIES: usize = 300;
/// Entradas lidas no máximo (arquivos incluídos).
const MAX_SCANNED: usize = 5000;

/// Lado (raiz).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    /// `nilo.projects`.
    #[default]
    Windows,
    /// `nilo.projects_wsl` (via `\\wsl.localhost\<distro>`).
    Wsl,
}

/// Uma pasta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Nome.
    pub name: String,
    /// Branch atual (`.git/HEAD`; commit curto se destacado; "git" se não deu para ler); `None` = sem git.
    pub branch: Option<String>,
}

/// Como abrir uma pasta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opener {
    /// VS Code (WSL: Remote-WSL).
    Code,
    /// Windows Terminal na pasta.
    Terminal,
    /// Explorer.
    Explorer,
}

/// Mensagens da aba.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Trocar de lado.
    Side(Side),
    /// Entrar na pasta `i` da lista.
    Enter(usize),
    /// Voltar ao nível `n` da trilha (0 = raiz).
    Crumb(usize),
    /// Resultado de uma listagem (pedido `req`).
    Listed(u64, Result<Vec<Entry>, String>),
    /// Mouse entrou/saiu da linha `i`.
    Hover(usize),
    /// Ver [`Msg::Hover`].
    Unhover(usize),
    /// Abrir a pasta `i` (`None` = a atual).
    Open(Opener, Option<usize>),
    /// Reler.
    Refresh,
}

/// Lista da pasta atual.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Listing {
    /// Nada pedido ainda.
    #[default]
    Idle,
    /// Lendo.
    Loading,
    /// Erro de leitura.
    Failed(String),
    /// Pastas.
    Ready(Vec<Entry>),
}

/// Estado da aba.
#[derive(Debug, Default)]
pub struct Projects {
    /// Lado atual.
    pub side: Side,
    /// Caminho (segmentos) em cada lado.
    pub path: [Vec<String>; 2],
    /// Lista atual.
    pub list: Listing,
    /// Pedido em curso (respostas antigas são descartadas).
    req: u64,
    /// Para qual (lado, caminho) a lista vale.
    shown: Option<(Side, Vec<String>)>,
    /// Linha sob o mouse.
    pub hover: Option<usize>,
}

fn idx(s: Side) -> usize {
    match s {
        Side::Windows => 0,
        Side::Wsl => 1,
    }
}

/// Raiz de cada lado (vazia = lado desligado na config).
pub fn has(cfg: &frog_devland_config::Nilo, s: Side) -> bool {
    match s {
        Side::Windows => !cfg.projects.is_empty(),
        Side::Wsl => !cfg.projects_wsl.is_empty(),
    }
}

/// Pasta no Windows (`\\wsl.localhost\<distro>\…` no WSL). Puro.
pub fn win_path(cfg: &frog_devland_config::Nilo, s: Side, segs: &[String]) -> PathBuf {
    let mut p = match s {
        Side::Windows => PathBuf::from(&cfg.projects),
        Side::Wsl => PathBuf::from(format!(r"\\wsl.localhost\{}{}", cfg.distro, cfg.projects_wsl.trim_end_matches('/').replace('/', r"\"))),
    };
    p.extend(segs);
    p
}

/// Caminho Linux (lado WSL). Puro.
pub fn linux_path(cfg: &frog_devland_config::Nilo, segs: &[String]) -> String {
    let mut s = cfg.projects_wsl.trim_end_matches('/').to_owned();
    for x in segs {
        s.push('/');
        s.push_str(x);
    }
    if s.is_empty() { "/".into() } else { s }
}

/// Codifica para URI (mantém `/` e não reservados). Puro.
fn uri_encode(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// `vscode-remote://wsl+<distro><caminho>`. Puro.
pub fn wsl_uri(distro: &str, linux: &str) -> String {
    format!("vscode-remote://wsl+{}{}", uri_encode(distro), uri_encode(linux))
}

/// Nome que pode virar segmento de caminho.
fn valid_segment(n: &str) -> bool {
    // Sem `:` (um `C:` trocaria a raiz no `PathBuf::extend`), separadores, controle ou `.`/`..`.
    !n.is_empty() && n != "." && n != ".." && !n.contains(['/', '\\', ':']) && !n.chars().any(char::is_control)
}

/// Lista só diretórios visíveis (sem `.x`, ocultos ou de sistema), em ordem sem caixa, com flag `.git`.
fn read(dir: PathBuf) -> Result<Vec<Entry>, String> {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    let rd = std::fs::read_dir(&dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => t!("Pasta não encontrada", "Folder not found").to_owned(),
        _ => e.to_string(),
    })?;
    let mut v = Vec::new();
    // Teto também no total lido (pasta com milhares de arquivos não é varrida inteira).
    for e in rd.flatten().take(MAX_SCANNED) {
        let Ok(name) = e.file_name().into_string() else { continue };
        if name.starts_with('.') || !valid_segment(&name) {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        if !md.is_dir() || md.file_attributes() & HIDDEN_OR_SYSTEM != 0 {
            continue;
        }
        v.push(name);
        if v.len() >= MAX_ENTRIES {
            break;
        }
    }
    v.sort_by_key(|n| n.to_lowercase());
    Ok(v.into_iter().map(|name| Entry { branch: branch_of(&dir.join(&name)), name }).collect())
}

/// Branch de um repositório pelo `.git/HEAD` (só lê um arquivo pequeno; não roda o git).
fn branch_of(repo: &std::path::Path) -> Option<String> {
    let git = repo.join(".git");
    if !git.exists() {
        return None;
    }
    // Só arquivo comum, no máximo 256 bytes (um HEAD gigante ou especial não trava a leitura).
    let head = std::fs::symlink_metadata(git.join("HEAD")).ok().filter(std::fs::Metadata::is_file).and_then(|_| {
        use std::io::Read;
        let mut s = String::new();
        std::fs::File::open(git.join("HEAD")).ok()?.take(256).read_to_string(&mut s).ok()?;
        Some(s)
    });
    Some(head.as_deref().and_then(parse_head).unwrap_or_else(|| "git".to_owned()))
}

/// `ref: refs/heads/main` → `main`; hash → 7 primeiros. Puro.
fn parse_head(s: &str) -> Option<String> {
    let s = s.trim();
    if let Some(r) = s.strip_prefix("ref:") {
        let r = r.trim();
        return Some(r.strip_prefix("refs/heads/").unwrap_or(r).chars().take(40).collect());
    }
    (s.len() >= 7 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s[..7].to_owned())
}

impl Projects {
    /// Segmentos do lado atual.
    pub fn segs(&self) -> &[String] {
        &self.path[idx(self.side)]
    }

    /// Lendo.
    pub fn busy(&self) -> bool {
        self.list == Listing::Loading
    }

    /// Escolhe um lado válido (o configurado).
    pub fn fix_side(&mut self, cfg: &frog_devland_config::Nilo) {
        if !has(cfg, self.side) {
            self.side = if has(cfg, Side::Windows) { Side::Windows } else { Side::Wsl };
        }
    }

    /// Lê a pasta atual se a lista não vale para ela (`wsl_ready` = pode tocar o lado WSL).
    pub fn ensure(&mut self, cfg: &frog_devland_config::Nilo, wsl_ready: bool) -> Task<Msg> {
        self.fix_side(cfg);
        let want = (self.side, self.segs().to_vec());
        if !has(cfg, self.side) || (self.side == Side::Wsl && !wsl_ready) || (self.shown.as_ref() == Some(&want) && self.list != Listing::Idle) {
            return Task::none();
        }
        self.load(cfg)
    }

    fn load(&mut self, cfg: &frog_devland_config::Nilo) -> Task<Msg> {
        self.req = self.req.wrapping_add(1);
        self.list = Listing::Loading;
        self.hover = None;
        self.shown = Some((self.side, self.segs().to_vec()));
        let (req, dir) = (self.req, win_path(cfg, self.side, self.segs()));
        actions::bg(move || Msg::Listed(req, read(dir)))
    }

    /// O WSL desligou: a lista do lado WSL deixa de valer.
    pub fn wsl_off(&mut self) {
        if self.side == Side::Wsl {
            self.list = Listing::Idle;
            self.shown = None;
        }
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg, cfg: &frog_devland_config::Nilo, wsl_ready: bool) -> Task<Msg> {
        match m {
            Msg::Side(s) => {
                self.side = s;
                return self.ensure(cfg, wsl_ready);
            }
            Msg::Enter(i) => {
                if let Listing::Ready(v) = &self.list
                    && let Some(e) = v.get(i)
                {
                    let name = e.name.clone();
                    self.path[idx(self.side)].push(name);
                    return self.ensure(cfg, wsl_ready);
                }
            }
            Msg::Crumb(n) => {
                self.path[idx(self.side)].truncate(n);
                return self.ensure(cfg, wsl_ready);
            }
            Msg::Listed(req, r) if req == self.req => {
                self.list = match r {
                    Ok(v) => Listing::Ready(v),
                    Err(e) => Listing::Failed(e),
                };
            }
            Msg::Listed(..) => {}
            Msg::Hover(i) => self.hover = Some(i),
            Msg::Unhover(i) if self.hover == Some(i) => self.hover = None,
            Msg::Unhover(_) => {}
            // Clique na fila quando o WSL caiu: não toca `\\wsl.localhost` (religaria o WSL).
            Msg::Open(how, i) if self.side == Side::Windows || wsl_ready => {
                let mut segs = self.segs().to_vec();
                if let Some(i) = i {
                    let Listing::Ready(v) = &self.list else { return Task::none() };
                    let Some(e) = v.get(i) else { return Task::none() };
                    segs.push(e.name.clone());
                }
                open_dir(cfg, how, self.side, &segs);
            }
            Msg::Open(..) => {}
            Msg::Refresh => {
                self.shown = None;
                return self.ensure(cfg, wsl_ready);
            }
        }
        Task::none()
    }
}

/// Abre a pasta (VS Code, Terminal ou Explorer).
fn open_dir(cfg: &frog_devland_config::Nilo, how: Opener, side: Side, segs: &[String]) {
    match how {
        Opener::Explorer => actions::folder(win_path(cfg, side, segs)),
        Opener::Terminal => match side {
            Side::Windows => actions::terminal(&cfg.msys_profile, Some(win_path(cfg, side, segs))),
            Side::Wsl => actions::wsl_terminal(&cfg.terminal_profile, &cfg.distro, &linux_path(cfg, segs)),
        },
        Opener::Code => {
            let exe = if cfg.vscode.is_empty() {
                frog_devland_win::system::local_app_data().map(|d| d.join(r"Programs\Microsoft VS Code\Code.exe"))
            } else {
                Some(PathBuf::from(&cfg.vscode))
            };
            let Some(exe) = exe else { return };
            let args = match side {
                Side::Windows => vec![win_path(cfg, side, segs).to_string_lossy().into_owned()],
                Side::Wsl => vec!["--folder-uri".into(), wsl_uri(&cfg.distro, &linux_path(cfg, segs))],
            };
            actions::exe(exe, args, "VS Code");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> frog_devland_config::Nilo {
        frog_devland_config::Nilo { projects: r"C:\p".into(), projects_wsl: "/home/eu/projects-wsl".into(), ..Default::default() }
    }

    #[test]
    fn paths() {
        let c = cfg();
        let segs = vec!["a b".to_owned(), "x".to_owned()];
        assert_eq!(win_path(&c, Side::Windows, &segs), PathBuf::from(r"C:\p\a b\x"));
        assert_eq!(win_path(&c, Side::Wsl, &[]), PathBuf::from(r"\\wsl.localhost\Ubuntu\home\eu\projects-wsl"));
        assert_eq!(linux_path(&c, &segs), "/home/eu/projects-wsl/a b/x");
        assert_eq!(wsl_uri("Ubuntu", "/home/eu/a b"), "vscode-remote://wsl+Ubuntu/home/eu/a%20b");
        assert!(!valid_segment(".."));
    }

    #[test]
    fn git_head() {
        assert_eq!(parse_head("ref: refs/heads/feat/x\n").as_deref(), Some("feat/x"));
        assert_eq!(parse_head("0123456789abcdef").as_deref(), Some("0123456"));
        assert_eq!(parse_head("lixo"), None);
    }

    #[test]
    fn navigation_and_stale_results() {
        let c = cfg();
        let mut p = Projects::default();
        let _ = p.ensure(&c, false);
        assert_eq!(p.list, Listing::Loading);
        let req = p.req;
        let _ = p.update(Msg::Listed(req, Ok(vec![Entry { name: "app".into(), branch: Some("main".into()) }])), &c, false);
        let _ = p.update(Msg::Enter(0), &c, false);
        assert_eq!(p.segs(), ["app".to_owned()]);
        let _ = p.update(Msg::Listed(req, Ok(vec![])), &c, false);
        assert_eq!(p.list, Listing::Loading, "resposta antiga descartada");
        let _ = p.update(Msg::Crumb(0), &c, false);
        assert!(p.segs().is_empty());
        let before = p.req;
        let _ = p.update(Msg::Side(Side::Wsl), &c, false);
        assert_eq!(p.req, before, "WSL desligado: não lê \\\\wsl.localhost");
        let _ = p.ensure(&c, true);
        assert_eq!(p.req, before + 1, "WSL ligou: lê");
    }
}
