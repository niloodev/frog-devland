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
    /// Distros que são motores de container (`docker-desktop`, `podman-machine-default`, `rancher-desktop`).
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

/// Distros que são o motor de um app de containers, não um Linux do usuário.
const ENGINE_DISTROS: &[&str] = &["docker-desktop", "docker-desktop-data", "podman-machine-default", "rancher-desktop", "rancher-desktop-data"];

/// Detecta tudo. Bloqueia: fora da UI.
pub fn detect() -> Env {
    let (engine, distros): (Vec<Distro>, Vec<Distro>) = registry::wsl_distros().into_iter().partition(|d| ENGINE_DISTROS.iter().any(|e| d.name.eq_ignore_ascii_case(e)));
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

/// Caminho absoluto de unidade local (`C:\…`).
pub fn local_path(p: &Path) -> bool {
    let s = p.as_os_str().to_string_lossy();
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Raiz do MSYS2: a do desinstalador (se houver) ou `<unidade do sistema>\msys64`.
pub fn msys2_root() -> Option<PathBuf> {
    let uninstall = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    // O instalador do MSYS2 registra uma chave com GUID; o caminho padrão cobre quase todos.
    let reg = [Hive::User, Hive::Machine].into_iter().find_map(|h| registry::string_value(h, &format!(r"{uninstall}\MSYS2"), Some("InstallLocation"))).map(PathBuf::from);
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
        let npm = system::roaming_app_data().map(|r| r.join(r"npm\node_modules\@openai\codex\vendor\x86_64-pc-windows-msvc\codex\codex.exe"));
        first_file([system::local_app_data().map(|l| l.join(r"Microsoft\WinGet\Links\codex.exe")), npm])
    })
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
    fn local_paths_only() {
        assert!(local_path(Path::new(r"C:\x")));
        assert!(!local_path(Path::new(r"\\server\share")));
        assert!(!local_path(Path::new("relativo")));
    }
}
