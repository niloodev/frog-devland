//! O que existe nesta máquina (WSL, Docker, terminal, shells, editores, agentes de IA) e as regras do modo
//! `auto` da config. `detect()` bloqueia (registro e disco): chamar fora da UI. Nada aqui liga o WSL: as
//! distros vêm do registro, nunca do `wsl.exe`. Sem `unsafe` (FFI em `frog-devland-win`).
use frog_devland_win::registry::{self, Hive};
use frog_devland_win::system;
use std::path::{Path, PathBuf};

pub use frog_devland_win::registry::Distro;

/// Shell que dá para abrir num terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    /// PowerShell 7 (`pwsh.exe`).
    Pwsh,
    /// Windows PowerShell 5.1 (sempre presente).
    WindowsPowerShell,
    /// Git Bash (Git for Windows).
    GitBash,
    /// MSYS2.
    Msys2,
}

/// Shell encontrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    /// Qual.
    pub kind: ShellKind,
    /// Programa que abre a janela/console dele.
    pub exe: PathBuf,
}

/// O ambiente detectado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    /// Distros do WSL registradas (vazio = sem WSL). Só as do usuário: as do Docker Desktop, Podman e
    /// Rancher ficam em `engine_distros`.
    pub distros: Vec<Distro>,
    /// Distros que são motores de container (`docker-desktop`, `podman-machine-*`, `rancher-desktop`).
    pub engine_distros: Vec<String>,
    /// `docker.exe` do Windows (Docker Desktop, Rancher, Podman com o shim).
    pub docker_windows: Option<PathBuf>,
    /// Windows Terminal (`wt.exe`).
    pub wt: Option<PathBuf>,
    /// Shells encontrados, na ordem de preferência.
    pub shells: Vec<Shell>,
    /// VS Code (`Code.exe`), da instalação do usuário ou da máquina.
    pub vscode: Option<PathBuf>,
    /// `claude.exe` (Claude Code).
    pub claude: Option<PathBuf>,
    /// `codex.exe` (Codex CLI).
    pub codex: Option<PathBuf>,
}

impl Env {
    /// Há WSL utilizável (ao menos uma distro do usuário).
    pub fn has_wsl(&self) -> bool {
        !self.distros.is_empty()
    }

    /// A distro padrão do WSL (ou a 1ª).
    pub fn default_distro(&self) -> Option<&str> {
        self.distros.iter().find(|d| d.default).or_else(|| self.distros.first()).map(|d| d.name.as_str())
    }
}

/// Distros que são o motor de um app de containers, não um Linux do usuário (as do Podman por prefixo).
const ENGINE_DISTROS: &[&str] = &["docker-desktop", "docker-desktop-data", "rancher-desktop", "rancher-desktop-data"];
const PODMAN_PREFIX: &str = "podman-machine-";

/// A distro é o motor de um app de containers (`docker-desktop`, `podman-machine-*`, `rancher-desktop`). Puro.
pub fn is_engine_distro(name: &str) -> bool {
    ENGINE_DISTROS.iter().any(|e| name.eq_ignore_ascii_case(e)) || name.get(..PODMAN_PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(PODMAN_PREFIX))
}

/// Detecta tudo. Bloqueia: fora da UI.
pub fn detect() -> Env {
    let (engine, distros): (Vec<Distro>, Vec<Distro>) = registry::wsl_distros().into_iter().partition(|d| is_engine_distro(&d.name));
    let local = system::local_app_data();
    let pf = system::program_files();
    Env {
        distros,
        engine_distros: engine.into_iter().map(|d| d.name).collect(),
        docker_windows: docker_windows(pf),
        wt: local.map(|l| l.join(r"Microsoft\WindowsApps\wt.exe")).filter(|p| p.exists()),
        shells: shells(pf),
        vscode: first_file([local.map(|l| l.join(r"Programs\Microsoft VS Code\Code.exe")), pf.map(|p| p.join(r"Microsoft VS Code\Code.exe"))]),
        claude: claude_exe(),
        codex: codex_exe(),
    }
}

fn first_file<const N: usize>(c: [Option<PathBuf>; N]) -> Option<PathBuf> {
    c.into_iter().flatten().find(|p| p.is_file())
}

/// `docker.exe` do Windows: PATH (só caminho local) ou a pasta do Docker Desktop.
fn docker_windows(pf: Option<&Path>) -> Option<PathBuf> {
    in_path("docker.exe").or_else(|| first_file([pf.map(|p| p.join(r"Docker\Docker\resources\bin\docker.exe"))]))
}

/// `exe` nas entradas locais do PATH do processo (nada relativo nem de rede).
fn in_path(exe: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).filter(|d| local_path(d)).map(|d| d.join(exe)).find(|p| p.is_file())
}

/// Caminho absoluto de unidade local (`C:\…`): sem UNC (`\\host`, que autenticaria via SMB), dispositivo
/// (`\\.\`, `\\?\`), relativo nem `..`. A regra única do app para caminhos vindos de fora (variável de
/// ambiente, config, registro). Puro.
pub fn local_path(p: &Path) -> bool {
    use std::path::{Component, Prefix};
    let mut c = p.components();
    matches!(c.next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_)))
        && matches!(c.next(), Some(Component::RootDir))
        && c.all(|x| matches!(x, Component::Normal(_)))
}

/// Raiz do MSYS2: a do desinstalador (se houver) ou `<unidade do sistema>\msys64`.
pub fn msys2_root() -> Option<PathBuf> {
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    // O instalador do MSYS2 registra uma chave com GUID: procura pelo `DisplayName` ("MSYS2 64bit").
    let reg = [Hive::User, Hive::Machine].into_iter().find_map(|h| {
        registry::subkeys(h, UNINSTALL, 4096).into_iter().find_map(|k| {
            let sub = format!(r"{UNINSTALL}\{k}");
            registry::string_value(h, &sub, Some("DisplayName")).filter(|n| n.starts_with("MSYS2"))?;
            registry::string_value(h, &sub, Some("InstallLocation")).map(PathBuf::from).filter(|p| local_path(p))
        })
    });
    let default = system::windows_dir().and_then(|w| w.components().next()).map(|d| PathBuf::from(format!(r"{}\msys64", d.as_os_str().to_string_lossy())));
    [reg, default].into_iter().flatten().find(|p| p.join(r"usr\bin\bash.exe").is_file())
}

fn shells(pf: Option<&Path>) -> Vec<Shell> {
    let mut out = Vec::new();
    if let Some(p) = in_path("pwsh.exe").or_else(|| first_file([pf.map(|p| p.join(r"PowerShell\7\pwsh.exe"))])) {
        out.push(Shell { kind: ShellKind::Pwsh, exe: p });
    }
    if let Some(p) = system::windows_dir().map(|w| w.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")).filter(|p| p.is_file()) {
        out.push(Shell { kind: ShellKind::WindowsPowerShell, exe: p });
    }
    let git = [Hive::User, Hive::Machine].into_iter().find_map(|h| registry::string_value(h, r"Software\GitForWindows", Some("InstallPath"))).map(PathBuf::from);
    if let Some(p) = first_file([git.map(|g| g.join("git-bash.exe")), pf.map(|p| p.join(r"Git\git-bash.exe"))]) {
        out.push(Shell { kind: ShellKind::GitBash, exe: p });
    }
    if let Some(p) = msys2_root().map(|r| r.join(r"usr\bin\mintty.exe")).filter(|p| p.is_file()) {
        out.push(Shell { kind: ShellKind::Msys2, exe: p });
    }
    out
}

/// `claude.exe`: PATH, `~\.local\bin` (instalador nativo), links do WinGet ou o `~/.local/bin` do MSYS2.
pub fn claude_exe() -> Option<PathBuf> {
    in_path("claude.exe").or_else(|| {
        let home = system::user_profile()?;
        let user = home.file_name()?.to_owned();
        let msys = msys2_root().map(|r| r.join("home").join(user).join(r".local\bin\claude.exe"));
        first_file([Some(home.join(r".local\bin\claude.exe")), system::local_app_data().map(|l| l.join(r"Microsoft\WinGet\Links\claude.exe")), msys])
    })
}

/// `codex.exe`: PATH, links do WinGet ou o binário que o pacote npm `@openai/codex` traz (o `codex.cmd` do
/// npm precisaria de `cmd /c`, que o app não usa).
pub fn codex_exe() -> Option<PathBuf> {
    in_path("codex.exe").or_else(|| {
        // Prefixo global do npm: o `prefix=` do `~\.npmrc` (só caminho local absoluto) ou `%APPDATA%\npm`.
        let npmrc = system::user_profile().and_then(|h| read_small(&h.join(".npmrc"))).and_then(|t| npmrc_prefix(&t));
        let prefix = npmrc.or_else(|| system::roaming_app_data().map(|r| r.join("npm")));
        let pkg = prefix.map(|p| p.join(r"node_modules\@openai\codex\vendor"));
        let npm = |arch: &str| pkg.as_ref().map(|v| v.join(arch).join(r"codex\codex.exe"));
        first_file([system::local_app_data().map(|l| l.join(r"Microsoft\WinGet\Links\codex.exe")), npm("x86_64-pc-windows-msvc"), npm("aarch64-pc-windows-msvc")])
    })
}

/// Texto de um arquivo pequeno (até 64 KiB).
fn read_small(p: &Path) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(p).ok()?.take(64 * 1024).read_to_string(&mut s).ok()?;
    Some(s)
}

/// `prefix=` de um `.npmrc` (sem aspas), só se for caminho local absoluto. Puro.
pub fn npmrc_prefix(text: &str) -> Option<PathBuf> {
    text.lines()
        .filter_map(|l| l.trim().split_once('='))
        .filter(|(k, _)| k.trim() == "prefix")
        .map(|(_, v)| PathBuf::from(v.trim().trim_matches('"')))
        .next_back()
        .filter(|p| local_path(p))
}

/// Onde o Docker roda, já decidido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Docker {
    /// `docker.exe` do Windows.
    Windows(PathBuf),
    /// Dentro da distro do WSL (`wsl -d <distro> --exec docker`).
    Wsl,
    /// Sem Docker na tela.
    Off,
}

/// `[dev] docker` + o que existe → backend. `auto`: o `docker.exe` do Windows se houver (Docker Desktop
/// atende o Windows e o WSL), senão o do WSL se houver WSL, senão nada. Puro.
pub fn docker_backend(cfg: &str, docker_windows: Option<&Path>, wsl: bool) -> Docker {
    match (cfg, docker_windows) {
        ("off", _) => Docker::Off,
        ("windows", Some(p)) => Docker::Windows(p.to_path_buf()),
        ("windows", None) => Docker::Off,
        ("wsl", _) => if wsl { Docker::Wsl } else { Docker::Off },
        (_, Some(p)) => Docker::Windows(p.to_path_buf()),
        (_, None) => if wsl { Docker::Wsl } else { Docker::Off },
    }
}

/// `[dev] wsl` + distros registradas → mostrar o WSL? Puro.
pub fn wsl_on(cfg: &str, distros: usize) -> bool {
    cfg != "off" && distros > 0
}

/// Onde abrir terminais.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminal {
    /// Windows Terminal.
    Wt(PathBuf),
    /// Console próprio do Windows (sem WT).
    Console,
}

/// `[dev] terminal` + `wt.exe` → terminal. `wt` sem o WT instalado cai no console. Puro.
pub fn terminal(cfg: &str, wt: Option<&Path>) -> Terminal {
    match (cfg, wt) {
        ("console", _) | (_, None) => Terminal::Console,
        (_, Some(p)) => Terminal::Wt(p.to_path_buf()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_auto_prefers_windows_then_wsl() {
        let exe = Path::new(r"C:\Docker\docker.exe");
        assert_eq!(docker_backend("auto", Some(exe), true), Docker::Windows(exe.into()));
        assert_eq!(docker_backend("auto", None, true), Docker::Wsl, "Docker só no WSL (o caso de hoje do autor)");
        assert_eq!(docker_backend("auto", None, false), Docker::Off);
        assert_eq!(docker_backend("wsl", Some(exe), true), Docker::Wsl);
        assert_eq!(docker_backend("wsl", None, false), Docker::Off);
        assert_eq!(docker_backend("windows", None, true), Docker::Off);
        assert_eq!(docker_backend("off", Some(exe), true), Docker::Off);
    }

    #[test]
    fn wsl_and_terminal_rules() {
        assert!(wsl_on("auto", 1));
        assert!(!wsl_on("auto", 0), "sem distro = sem WSL");
        assert!(!wsl_on("off", 3));
        let wt = Path::new(r"C:\wt.exe");
        assert_eq!(terminal("auto", Some(wt)), Terminal::Wt(wt.into()));
        assert_eq!(terminal("auto", None), Terminal::Console);
        assert_eq!(terminal("wt", None), Terminal::Console, "pediu WT mas não tem");
        assert_eq!(terminal("console", Some(wt)), Terminal::Console);
    }

    #[test]
    fn default_distro_and_engines() {
        let d = |n: &str, def: bool| Distro { name: n.into(), base: PathBuf::new(), version: 2, default: def };
        let e = Env { distros: vec![d("Debian", false), d("Ubuntu", true)], ..Env::default() };
        assert_eq!(e.default_distro(), Some("Ubuntu"));
        let e = Env { distros: vec![d("Debian", false)], ..Env::default() };
        assert_eq!(e.default_distro(), Some("Debian"));
        assert!(!Env::default().has_wsl());
    }

    #[test]
    fn engines_and_npm_prefix() {
        assert!(is_engine_distro("podman-machine-default") && is_engine_distro("Podman-Machine-dev") && is_engine_distro("docker-desktop"));
        assert!(!is_engine_distro("Ubuntu") && !is_engine_distro("podman"));
        assert_eq!(npmrc_prefix("; comentário\nprefix = \"D:\\node\\global\"\n"), Some(PathBuf::from(r"D:\node\global")));
        assert_eq!(npmrc_prefix("prefix=~/npm"), None, "só caminho local absoluto");
        assert_eq!(npmrc_prefix(r"prefix=\\srv\npm"), None);
        assert_eq!(npmrc_prefix("registry=https://x"), None);
    }

    #[test]
    fn local_paths_only() {
        assert!(local_path(Path::new(r"C:\x")));
        assert!(local_path(Path::new("D:/x/y")));
        assert!(!local_path(Path::new(r"\\server\share")), "UNC");
        assert!(!local_path(Path::new(r"\\.\pipe\x")), "dispositivo");
        assert!(!local_path(Path::new(r"C:\Users\..\x")), "..");
        assert!(!local_path(Path::new(r"C:x")), "relativo à unidade");
        assert!(!local_path(Path::new("relativo")));
    }
}
