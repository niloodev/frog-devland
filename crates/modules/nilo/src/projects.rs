//! Aba Projetos: pastas de desenvolvimento do Windows e do WSL. Lista só diretórios, numa thread curta,
//! ao abrir a aba, navegar ou atualizar (sem watcher). O lado WSL (e um `projects` em
//! `\\wsl.localhost\<distro>\…`) só é lido com o WSL ligado (tocar `\\wsl.localhost` ligaria a distro).
//! Os dois lados na mesma pasta viram uma lista só (o `Nilo` esvazia o lado repetido; [`same_folder`]).
use crate::actions::{self, Run};
use frog_devland_env::Terminal;
use frog_devland_i18n::{fmt, t};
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
    /// Terminal/VS Code abriu (ou o erro, mostrado no painel).
    Opened(Result<(), String>),
}

/// Com o que abrir as pastas (do ambiente detectado).
#[derive(Debug, Clone)]
pub struct Openers {
    /// Onde abrir terminais.
    pub term: Terminal,
    /// 1º PowerShell detectado (terminal do lado Windows sem o WT).
    pub shell: Option<PathBuf>,
    /// `Code.exe` (config ou detectado).
    pub vscode: Option<PathBuf>,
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
    /// Erro ao abrir o terminal/VS Code (até a próxima ação).
    pub open_error: Option<String>,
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

/// `\\wsl.localhost\<distro>\…` ou `\\wsl$\<distro>\…` (barras de qualquer lado) → (distro, caminho Linux).
/// Puro.
pub fn split_unc(s: &str) -> Option<(String, String)> {
    let s = s.replace('/', "\\");
    let low = s.to_ascii_lowercase();
    let rest = [r"\\wsl.localhost\", r"\\wsl$\"].iter().find_map(|p| low.starts_with(p).then(|| &s[p.len()..]))?;
    let (distro, path) = rest.split_once('\\').unwrap_or((rest, ""));
    if distro.is_empty() {
        return None;
    }
    let linux = format!("/{}", path.trim_matches('\\').replace('\\', "/"));
    Some((distro.to_owned(), linux))
}

/// Os dois lados (`projects` e `projects_wsl`) são a mesma pasta? Devolve o lado que fica: Windows se
/// `projects` é local (`C:\x` = `/mnt/c/x`), WSL se é `\\wsl.localhost\<distro>\…` (= `/…`). Puro.
pub fn same_folder(projects: &str, projects_wsl: &str, distro: &str) -> Option<Side> {
    if projects.is_empty() || projects_wsl.is_empty() {
        return None;
    }
    let lin = projects_wsl.trim_end_matches('/');
    if let Some((d, l)) = split_unc(projects) {
        let l = l.trim_end_matches('/');
        return (d.eq_ignore_ascii_case(distro) && l == lin).then_some(Side::Wsl);
    }
    // `/mnt/c/x` → `c:\x` (o NTFS não distingue maiúsculas).
    let rest = lin.strip_prefix("/mnt/")?;
    let (drive, tail) = rest.split_once('/').unwrap_or((rest, ""));
    if drive.len() != 1 || !drive.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    let from_wsl = format!(r"{drive}:\{}", tail.replace('/', "\\")).to_lowercase();
    let win = projects.replace('/', "\\").to_lowercase();
    (win.trim_end_matches('\\') == from_wsl.trim_end_matches('\\')).then_some(Side::Windows)
}

/// O lado precisa do WSL pronto para ser lido/aberto (o lado WSL e um `projects` em `\\wsl.localhost`).
pub fn needs_wsl(cfg: &frog_devland_config::Nilo, s: Side) -> bool {
    s == Side::Wsl || split_unc(&cfg.projects).is_some()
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
        if !has(cfg, self.side) || (needs_wsl(cfg, self.side) && !wsl_ready) || (self.shown.as_ref() == Some(&want) && self.list != Listing::Idle) {
            return Task::none();
        }
        self.load(cfg)
    }

    fn load(&mut self, cfg: &frog_devland_config::Nilo) -> Task<Msg> {
        self.req = self.req.wrapping_add(1);
        self.hover = None;
        self.shown = Some((self.side, self.segs().to_vec()));
        // `\\wsl.localhost` de outra distro: só a nossa é conferida como rodando (tocar a outra a ligaria).
        if self.side == Side::Windows
            && let Some((d, _)) = split_unc(&cfg.projects).filter(|(d, _)| !d.eq_ignore_ascii_case(&cfg.distro))
        {
            self.list = Listing::Failed(fmt(t!("A pasta é de outra distro do WSL ({}).", "The folder belongs to another WSL distro ({})."), &[&d]));
            return Task::none();
        }
        self.list = Listing::Loading;
        let (req, dir) = (self.req, win_path(cfg, self.side, self.segs()));
        actions::bg(move || Msg::Listed(req, read(dir)))
    }

    /// O WSL desligou: a lista do lado que depende dele deixa de valer.
    pub fn wsl_off(&mut self, cfg: &frog_devland_config::Nilo) {
        if needs_wsl(cfg, self.side) {
            self.list = Listing::Idle;
            self.shown = None;
        }
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg, cfg: &frog_devland_config::Nilo, wsl_ready: bool, o: &Openers) -> Task<Msg> {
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
            Msg::Open(how, i) if !needs_wsl(cfg, self.side) || wsl_ready => {
                let mut segs = self.segs().to_vec();
                if let Some(i) = i {
                    let Listing::Ready(v) = &self.list else { return Task::none() };
                    let Some(e) = v.get(i) else { return Task::none() };
                    segs.push(e.name.clone());
                }
                self.open_error = None;
                return open_dir(cfg, o, how, self.side, &segs);
            }
            Msg::Open(..) => {}
            Msg::Opened(r) => self.open_error = r.err(),
            Msg::Refresh => {
                self.shown = None;
                return self.ensure(cfg, wsl_ready);
            }
        }
        Task::none()
    }
}

/// (distro, caminho Linux) da pasta: o lado WSL ou um `projects` em `\\wsl.localhost` (`None` = pasta do
/// Windows). Puro.
fn linux_target(cfg: &frog_devland_config::Nilo, side: Side, segs: &[String]) -> Option<(String, String)> {
    match side {
        Side::Wsl => Some((cfg.distro.clone(), linux_path(cfg, segs))),
        Side::Windows => {
            let (d, root) = split_unc(&cfg.projects)?;
            let mut s = root.trim_end_matches('/').to_owned();
            for x in segs {
                s.push('/');
                s.push_str(x);
            }
            Some((d, if s.is_empty() { "/".into() } else { s }))
        }
    }
}

/// Como abrir o terminal numa pasta: WSL = `wsl -d <distro> --cd <pasta>` (perfil do WSL); Windows com o
/// WT = aba no perfil do MSYS (se houver) ou no padrão, na pasta; sem o WT = o 1º PowerShell no console.
/// `Err` = texto para a tela. Puro.
pub(crate) fn terminal_run(cfg: &frog_devland_config::Nilo, o: &Openers, side: Side, segs: &[String]) -> Result<Run, String> {
    if let Some((distro, linux)) = linux_target(cfg, side, segs) {
        let wsl = actions::wsl_exe().ok_or(t!("wsl.exe não encontrado", "wsl.exe not found"))?;
        return actions::wsl_run(&wsl, &distro, Some(&linux), &cfg.terminal_profile).ok_or_else(|| t!("distro ou pasta inválida", "invalid distro or folder").into());
    }
    let dir = Some(win_path(cfg, side, segs));
    match &o.term {
        Terminal::Wt(_) => Ok(Run { dir, profile: cfg.msys_profile.clone(), ..Run::default() }),
        Terminal::Console => {
            let shell = o.shell.clone().ok_or(t!("PowerShell não encontrado", "PowerShell not found"))?;
            Ok(Run { exe: Some(shell), dir, ..Run::default() })
        }
    }
}

/// Abre a pasta (VS Code, Terminal ou Explorer); terminal e VS Code devolvem o resultado.
fn open_dir(cfg: &frog_devland_config::Nilo, o: &Openers, how: Opener, side: Side, segs: &[String]) -> Task<Msg> {
    match how {
        Opener::Explorer => {
            actions::folder(win_path(cfg, side, segs));
            Task::none()
        }
        Opener::Terminal => match terminal_run(cfg, o, side, segs) {
            Ok(r) => {
                let t = o.term.clone();
                actions::bg(move || Msg::Opened(actions::open_terminal(&t, &r)))
            }
            Err(e) => Task::done(Msg::Opened(Err(e))),
        },
        Opener::Code => {
            let Some(exe) = o.vscode.clone() else { return Task::done(Msg::Opened(Err(t!("VS Code não encontrado", "VS Code not found").into()))) };
            let args = match linux_target(cfg, side, segs) {
                Some((distro, linux)) => vec!["--folder-uri".into(), wsl_uri(&distro, &linux)],
                None => vec![win_path(cfg, side, segs).to_string_lossy().into_owned()],
            };
            actions::bg(move || Msg::Opened(actions::open_exe(&exe, args)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> frog_devland_config::Nilo {
        // A distro vem escrita (o padrão da config é vazio = a padrão do WSL).
        frog_devland_config::Nilo { distro: "Ubuntu".into(), projects: r"C:\p".into(), projects_wsl: "/home/eu/projects-wsl".into(), ..Default::default() }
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

    fn openers(term: Terminal) -> Openers {
        Openers { term, shell: Some(PathBuf::from(r"C:\PS\pwsh.exe")), vscode: None }
    }

    #[test]
    fn navigation_and_stale_results() {
        let c = cfg();
        let o = openers(Terminal::Console);
        let mut p = Projects::default();
        let _ = p.ensure(&c, false);
        assert_eq!(p.list, Listing::Loading);
        let req = p.req;
        let _ = p.update(Msg::Listed(req, Ok(vec![Entry { name: "app".into(), branch: Some("main".into()) }])), &c, false, &o);
        let _ = p.update(Msg::Enter(0), &c, false, &o);
        assert_eq!(p.segs(), ["app".to_owned()]);
        let _ = p.update(Msg::Listed(req, Ok(vec![])), &c, false, &o);
        assert_eq!(p.list, Listing::Loading, "resposta antiga descartada");
        let _ = p.update(Msg::Crumb(0), &c, false, &o);
        assert!(p.segs().is_empty());
        let before = p.req;
        let _ = p.update(Msg::Side(Side::Wsl), &c, false, &o);
        assert_eq!(p.req, before, "WSL desligado: não lê \\\\wsl.localhost");
        let _ = p.ensure(&c, true);
        assert_eq!(p.req, before + 1, "WSL ligou: lê");
    }

    #[test]
    fn unc_projects_wait_for_wsl() {
        let mut c = cfg();
        c.projects = r"\\wsl.localhost\Ubuntu\home\eu\p".into();
        c.projects_wsl.clear();
        let mut p = Projects::default();
        let _ = p.ensure(&c, false);
        assert_eq!(p.list, Listing::Idle, "\\\\wsl.localhost só com o WSL pronto");
        let _ = p.ensure(&c, true);
        assert_eq!(p.list, Listing::Loading);
        // De outra distro: nem lê (a nossa é a única conferida).
        c.projects = r"\\wsl$\Debian\x".into();
        let mut p = Projects::default();
        let _ = p.ensure(&c, true);
        assert!(matches!(p.list, Listing::Failed(_)));
    }

    #[test]
    fn unc_and_same_folder() {
        assert_eq!(split_unc(r"\\wsl.localhost\Ubuntu\home\eu\p\"), Some(("Ubuntu".into(), "/home/eu/p".into())));
        assert_eq!(split_unc("//wsl$/Ubuntu"), Some(("Ubuntu".into(), "/".into())));
        assert_eq!(split_unc(r"C:\x"), None);
        assert_eq!(split_unc(r"\\wsl.localhost\"), None);
        assert_eq!(same_folder(r"C:\Users\Eu\p\", "/mnt/c/Users/eu/p", "Ubuntu"), Some(Side::Windows));
        assert_eq!(same_folder(r"C:\p", "/mnt/d/p", "Ubuntu"), None);
        assert_eq!(same_folder(r"\\wsl.localhost\ubuntu\home\eu\p", "/home/eu/p/", "Ubuntu"), Some(Side::Wsl));
        assert_eq!(same_folder(r"\\wsl.localhost\Debian\home\eu\p", "/home/eu/p", "Ubuntu"), None, "outra distro");
        assert_eq!(same_folder(r"C:\p", "", "Ubuntu"), None);
    }

    #[test]
    fn terminal_per_side() {
        let c = cfg();
        let wt = openers(Terminal::Wt(PathBuf::from(r"C:\wt.exe")));
        let r = terminal_run(&c, &wt, Side::Windows, &["a".into()]).unwrap();
        assert_eq!((r.exe, r.dir, r.profile.as_str()), (None, Some(PathBuf::from(r"C:\p\a")), ""), "WT: aba no perfil padrão, na pasta");
        let r = terminal_run(&c, &openers(Terminal::Console), Side::Windows, &[]).unwrap();
        assert_eq!(r.exe, Some(PathBuf::from(r"C:\PS\pwsh.exe")), "sem WT: o PowerShell");
        let none = Openers { shell: None, ..openers(Terminal::Console) };
        assert!(terminal_run(&c, &none, Side::Windows, &[]).is_err());
        let r = terminal_run(&c, &wt, Side::Wsl, &["x".into()]).unwrap();
        assert_eq!(r.args, ["-d", "Ubuntu", "--cd", "/home/eu/projects-wsl/x"]);
        let mut unc = cfg();
        unc.projects = r"\\wsl.localhost\Ubuntu\home\eu\p".into();
        assert_eq!(terminal_run(&unc, &wt, Side::Windows, &[]).unwrap().args, ["-d", "Ubuntu", "--cd", "/home/eu/p"], "\\\\wsl.localhost: terminal do WSL");
    }
}
