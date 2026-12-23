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
    /// Cygwin.
    Cygwin,
}

/// Motor de containers (CLI parecida com a do `docker`; as diferenças ficam em `nilo::docker`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Engine {
    /// Docker (Docker Desktop, Rancher com moby, Docker na distro).
    #[default]
    Docker,
    /// Podman.
    Podman,
    /// nerdctl (Rancher com containerd).
    Nerdctl,
}

impl Engine {
    /// Nome na tela (igual em todo idioma).
    pub fn name(self) -> &'static str {
        match self {
            Self::Docker => "Docker",
            Self::Podman => "Podman",
            Self::Nerdctl => "nerdctl",
        }
    }
}

/// Editor que abre uma pasta pela linha de comando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKind {
    /// VS Code.
    VsCode,
    /// VS Code Insiders.
    Insiders,
    /// IDE do JetBrains (posição em [`JETBRAINS`]).
    JetBrains(usize),
}

/// IDEs do JetBrains: chave da config, nome e executável em `bin`.
pub const JETBRAINS: [(&str, &str, &str); 9] = [
    ("idea", "IntelliJ IDEA", "idea64.exe"),
    ("pycharm", "PyCharm", "pycharm64.exe"),
    ("webstorm", "WebStorm", "webstorm64.exe"),
    ("phpstorm", "PhpStorm", "phpstorm64.exe"),
    ("goland", "GoLand", "goland64.exe"),
    ("rider", "Rider", "rider64.exe"),
    ("clion", "CLion", "clion64.exe"),
    ("rustrover", "RustRover", "rustrover64.exe"),
    ("rubymine", "RubyMine", "rubymine64.exe"),
];

impl EditorKind {
    /// Valor em `[dev] editor`.
    pub fn key(self) -> &'static str {
        match self {
            Self::VsCode => "vscode",
            Self::Insiders => "vscode-insiders",
            Self::JetBrains(i) => JETBRAINS[i].0,
        }
    }

    /// O editor de uma chave da config (`auto` ou desconhecida = `None`). Puro.
    pub fn from_key(k: &str) -> Option<Self> {
        [Self::VsCode, Self::Insiders].into_iter().chain((0..JETBRAINS.len()).map(Self::JetBrains)).find(|e| e.key() == k)
    }

    /// Nome na tela (igual em todo idioma).
    pub fn name(self) -> &'static str {
        match self {
            Self::VsCode => "VS Code",
            Self::Insiders => "VS Code Insiders",
            Self::JetBrains(i) => JETBRAINS[i].1,
        }
    }

    /// Entende `--folder-uri vscode-remote://…` (os outros recebem a pasta do WSL pelo caminho do Windows).
    pub fn is_vscode(self) -> bool {
        matches!(self, Self::VsCode | Self::Insiders)
    }
}

/// Editor encontrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// Qual.
    pub kind: EditorKind,
    /// O `.exe` (nunca o `.cmd`).
    pub exe: PathBuf,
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
    /// Distros que são motores de container (`docker-desktop`, `podman-*`, `rancher-desktop`).
    pub engine_distros: Vec<String>,
    /// Motor de containers do Windows: `docker.exe` (Docker Desktop, Rancher), `podman.exe` ou `nerdctl.exe`.
    pub containers: Option<(Engine, PathBuf)>,
    /// Windows Terminal (`wt.exe`).
    pub wt: Option<PathBuf>,
    /// Shells encontrados, na ordem de preferência.
    pub shells: Vec<Shell>,
    /// Editores encontrados: VS Code, Insiders e as IDEs do JetBrains.
    pub editors: Vec<Editor>,
    /// `claude.exe` (Claude Code).
    pub claude: Option<PathBuf>,
    /// `codex.exe` (Codex CLI).
    pub codex: Option<PathBuf>,
    /// `copilot.exe` (GitHub Copilot CLI).
    pub copilot: Option<PathBuf>,
    /// `agy.exe` (Google Antigravity CLI).
    pub antigravity: Option<PathBuf>,
    /// `opencode.exe`.
    pub opencode: Option<PathBuf>,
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
const PODMAN_PREFIX: &str = "podman-";

/// A distro é o motor de um app de containers (`docker-desktop`, `podman-*`, `rancher-desktop`). Puro.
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
        containers: containers(local, pf),
        wt: local.map(|l| l.join(r"Microsoft\WindowsApps\wt.exe")).filter(|p| p.exists()),
        shells: shells(pf),
        editors: editors(local, pf),
        claude: claude_exe(),
        codex: codex_exe(),
        copilot: copilot_exe(),
        antigravity: antigravity_exe(),
        opencode: opencode_exe(),
    }
}

fn first_file<const N: usize>(c: [Option<PathBuf>; N]) -> Option<PathBuf> {
    c.into_iter().flatten().find(|p| p.is_file())
}

/// Motor do Windows: `docker.exe`, `podman.exe`, `nerdctl.exe` (PATH só com caminho local, ou a pasta padrão). O
/// Rancher traz o `docker.exe` mesmo com o containerd escolhido: aí vale o `nerdctl.exe` ao lado.
fn containers(local: Option<&Path>, pf: Option<&Path>) -> Option<(Engine, PathBuf)> {
    if let Some(d) = in_path("docker.exe").or_else(|| first_file([pf.map(|p| p.join(r"Docker\Docker\resources\bin\docker.exe"))])) {
        let nerdctl = d.with_file_name("nerdctl.exe");
        if in_rancher(&d) && nerdctl.is_file() && rancher_settings(local, system::roaming_app_data()).is_some_and(|s| rancher_containerd(&s)) {
            return Some((Engine::Nerdctl, nerdctl));
        }
        return Some((Engine::Docker, d));
    }
    let podman = in_path("podman.exe").or_else(|| first_file([pf.map(|p| p.join(r"Podman\podman.exe")), pf.map(|p| p.join(r"RedHat\Podman\podman.exe")), local.map(|l| l.join(r"Programs\Podman\podman.exe"))]));
    podman.map(|p| (Engine::Podman, p)).or_else(|| in_path("nerdctl.exe").map(|p| (Engine::Nerdctl, p)))
}

/// O `settings.json` do Rancher: na pasta local ou, nas versões antigas, na Roaming.
fn rancher_settings(local: Option<&Path>, roaming: Option<&Path>) -> Option<String> {
    [local, roaming].into_iter().flatten().find_map(|r| read_small(&r.join(r"rancher-desktop\settings.json")))
}

/// Há a distro do Rancher Desktop no registro (não liga nada). Bloqueia (registro).
pub fn has_rancher_distro() -> bool {
    registry::wsl_distros().iter().any(|d| d.name.eq_ignore_ascii_case("rancher-desktop"))
}

/// O programa é do Rancher Desktop (o `nerdctl.exe` dele roda por `wsl -d rancher-desktop`). Puro.
pub fn in_rancher(exe: &Path) -> bool {
    exe.components().any(|c| ["Rancher Desktop", "rancher-desktop"].iter().any(|n| c.as_os_str().eq_ignore_ascii_case(n)))
}

/// O `settings.json` do Rancher escolheu o containerd (e não o moby). Puro.
pub fn rancher_containerd(json: &str) -> bool {
    let after = json.split_once("\"containerEngine\"").map_or("", |(_, r)| r);
    match (after.find("\"containerd\""), after.find("\"moby\"")) {
        (Some(c), Some(m)) => c < m,
        (c, _) => c.is_some(),
    }
}

/// VS Code, Insiders e as IDEs do JetBrains (Toolbox 1 e 2 e instalador comum).
fn editors(local: Option<&Path>, pf: Option<&Path>) -> Vec<Editor> {
    let code = |dir: &str, exe: &str| first_file([local.map(|l| l.join("Programs").join(dir).join(exe)), pf.map(|p| p.join(dir).join(exe))]);
    let mut out = Vec::new();
    out.extend(code("Microsoft VS Code", "Code.exe").map(|exe| Editor { kind: EditorKind::VsCode, exe }));
    out.extend(code("Microsoft VS Code Insiders", "Code - Insiders.exe").map(|exe| Editor { kind: EditorKind::Insiders, exe }));
    let mut bins: Vec<PathBuf> = [local.map(|l| l.join("Programs")), pf.map(|p| p.join("JetBrains"))].into_iter().flatten().flat_map(|r| subdirs(&r)).map(|d| d.join("bin")).collect();
    // Toolbox 1: `apps\<IDE>\ch-0\<versão>\bin`.
    let apps = local.map(|l| subdirs(&l.join(r"JetBrains\Toolbox\apps"))).unwrap_or_default();
    bins.extend(apps.iter().flat_map(|a| subdirs(a)).flat_map(|c| subdirs(&c)).map(|v| v.join("bin")));
    out.extend(JETBRAINS.iter().enumerate().filter_map(|(i, (_, _, exe))| {
        // Várias versões: a mais nova.
        let newest = bins.iter().filter_map(|b| Some((std::fs::metadata(b.join(exe)).ok()?.modified().ok()?, b.join(exe)))).max()?;
        Some(Editor { kind: EditorKind::JetBrains(i), exe: newest.1 })
    }));
    out
}

/// Subpastas de `d` (até 256 entradas).
fn subdirs(d: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(d).map(|r| r.flatten().take(256).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()).unwrap_or_default()
}

/// `exe` nas entradas locais do PATH do processo (nada relativo nem de rede).
fn in_path(exe: &str) -> Option<PathBuf> {
    // O PATH deste processo é o de quando ele abriu: o do registro traz o que foi instalado depois.
    let reg = |h, k| registry::string_value(h, k, Some("Path"));
    let now = std::env::var("PATH").ok();
    let later = [(Hive::User, "Environment"), (Hive::Machine, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment")];
    let find = |path: String| std::env::split_paths(&path).filter(|d| local_path(d) && !is_shim(d)).map(|d| d.join(exe)).find(|p| p.is_file());
    now.and_then(find).or_else(|| later.into_iter().filter_map(|(h, k)| reg(h, k)).find_map(find))
}

/// Pasta que o VS Code põe no PATH com um `copilot.exe` que só chama (ou oferece instalar) o Copilot CLI. Puro.
fn is_shim(dir: &Path) -> bool {
    dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("copilot-shim"))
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

/// Raiz do Cygwin: só a que o instalador registra (uma pasta solta na raiz do disco pode ser de outro usuário).
fn cygwin_root() -> Option<PathBuf> {
    let reg = |h| registry::string_value(h, r"Software\Cygwin\setup", Some("rootdir")).map(PathBuf::from);
    [Hive::Machine, Hive::User].into_iter().filter_map(reg).filter(|p| local_path(p)).find(|p| p.join(r"bin\mintty.exe").is_file())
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
    if let Some(p) = cygwin_root().map(|r| r.join(r"bin\mintty.exe")).filter(|p| p.is_file()) {
        out.push(Shell { kind: ShellKind::Cygwin, exe: p });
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

/// Exe de um CLI no PATH ou nos links do WinGet (um PATH velho, de antes da instalação, ainda não os tem).
fn cli(exe: &str) -> Option<PathBuf> {
    in_path(exe).or_else(|| first_file([system::local_app_data().map(|l| l.join(r"Microsoft\WinGet\Links").join(exe))]))
}

/// `node_modules` global do npm: o `prefix=` do `~\.npmrc` (só caminho local absoluto) ou `%APPDATA%\npm`. Os `.cmd` do
/// npm precisariam de `cmd /c`, que o app não usa: quem chama aponta o `.exe` de dentro do pacote.
fn npm_modules() -> Option<PathBuf> {
    let npmrc = system::user_profile().and_then(|h| read_small(&h.join(".npmrc"))).and_then(|t| npmrc_prefix(&t));
    npmrc.or_else(|| system::roaming_app_data().map(|r| r.join("npm"))).map(|p| p.join("node_modules"))
}

/// O `.exe` do pacote de plataforma `dep` do pacote npm `pkg`: dentro dele ou ao lado (o npm escolhe).
fn npm_exe(pkg: &str, dep: &str, exe: &str) -> Option<PathBuf> {
    let m = npm_modules()?;
    first_file([Some(m.join(pkg).join("node_modules").join(dep).join(exe)), Some(m.join(dep).join(exe))])
}

/// `copilot.exe`: PATH (sem o lançador do VS Code), WinGet, a pasta do instalador ou o pacote npm `@github/copilot`.
pub fn copilot_exe() -> Option<PathBuf> {
    let npm = |arch| npm_exe(r"@github\copilot", arch, "copilot.exe");
    cli("copilot.exe")
        .or_else(|| first_file([system::local_app_data().map(|l| l.join(r"GitHubCopilotCLI\copilot.exe")), system::program_files().map(|p| p.join(r"GitHubCopilotCLI\copilot.exe"))]))
        .or_else(|| npm(r"@github\copilot-win32-x64"))
        .or_else(|| npm(r"@github\copilot-win32-arm64"))
}

/// `agy.exe` (Antigravity): PATH, WinGet ou a pasta do instalador dele.
pub fn antigravity_exe() -> Option<PathBuf> {
    cli("agy.exe").or_else(|| first_file([system::local_app_data().map(|l| l.join(r"agy\bin\agy.exe"))]))
}

/// `opencode.exe`: PATH, WinGet, a pasta do instalador ou o pacote npm `opencode-ai`.
pub fn opencode_exe() -> Option<PathBuf> {
    cli("opencode.exe")
        .or_else(|| first_file([system::user_profile().map(|h| h.join(r".opencode\bin\opencode.exe"))]))
        .or_else(|| ["opencode-windows-x64", "opencode-windows-x64-baseline", "opencode-windows-arm64"].into_iter().find_map(|d| npm_exe("opencode-ai", d, r"bin\opencode.exe")))
}

/// `codex.exe`: PATH, links do WinGet ou o pacote npm `@openai/codex` (o exe mora no pacote de plataforma; antes,
/// dentro do próprio).
pub fn codex_exe() -> Option<PathBuf> {
    let old = |triple: &str| Some(npm_modules()?.join(r"@openai\codex\vendor").join(triple).join(r"codex\codex.exe"));
    let npm = |(dep, triple): (&str, &str)| npm_exe(r"@openai\codex", dep, &format!(r"vendor\{triple}\bin\codex.exe")).or_else(|| first_file([old(triple)]));
    cli("codex.exe").or_else(|| [(r"@openai\codex-win32-x64", "x86_64-pc-windows-msvc"), (r"@openai\codex-win32-arm64", "aarch64-pc-windows-msvc")].into_iter().find_map(npm))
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

/// Onde o motor de containers roda, já decidido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Docker {
    /// Motor do Windows.
    Windows(Engine, PathBuf),
    /// Dentro da distro do WSL (`wsl -d <distro> --exec docker`).
    Wsl,
    /// Sem Docker na tela.
    Off,
}

/// `[dev] docker` + o que existe → backend. `auto`: o `docker.exe` do Windows se houver (Docker Desktop
/// atende o Windows e o WSL), senão o Docker do WSL se houver WSL, senão o Podman ou o nerdctl do Windows. Puro.
pub fn docker_backend(cfg: &str, windows: Option<&(Engine, PathBuf)>, wsl: bool) -> Docker {
    let win = windows.map_or(Docker::Off, |(e, p)| Docker::Windows(*e, p.clone()));
    match cfg {
        "off" => Docker::Off,
        "windows" => win,
        "wsl" => if wsl { Docker::Wsl } else { Docker::Off },
        _ if windows.is_some_and(|(e, _)| *e == Engine::Docker) || !wsl => win,
        _ => Docker::Wsl,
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

    /// `WANT` = nome do exe esperado (`codex.exe`…), com `APPDATA` num perfil descartável: `cargo test -- --ignored`.
    #[test]
    #[ignore = "precisa de um pacote npm de verdade"]
    fn live_npm_exe() {
        let want = std::env::var("WANT").unwrap();
        let found = [codex_exe(), copilot_exe(), opencode_exe()].into_iter().flatten().find(|p| p.ends_with(&want));
        println!("{found:?}");
        assert!(found.is_some_and(|p| p.to_string_lossy().contains("node_modules")));
    }

    #[test]
    fn the_vscode_launcher_is_not_the_copilot() {
        assert!(is_shim(Path::new(r"C:\p\bin\copilot-shim")) && !is_shim(Path::new(r"C:\p\bin")));
    }

    #[test]
    fn docker_auto_prefers_windows_then_wsl() {
        let win = (Engine::Docker, PathBuf::from(r"C:\Docker\docker.exe"));
        let exe = &win;
        assert_eq!(docker_backend("auto", Some(exe), true), Docker::Windows(Engine::Docker, exe.1.clone()));
        assert_eq!(docker_backend("auto", None, true), Docker::Wsl, "Docker só no WSL (o caso de hoje do autor)");
        assert_eq!(docker_backend("auto", None, false), Docker::Off);
        assert_eq!(docker_backend("wsl", Some(exe), true), Docker::Wsl);
        assert_eq!(docker_backend("wsl", None, false), Docker::Off);
        assert_eq!(docker_backend("windows", None, true), Docker::Off);
        assert_eq!(docker_backend("off", Some(exe), true), Docker::Off);
        // Podman do Windows: com uma distro, o Docker dela segue na frente (como antes); sem, ou escolhido, vale.
        let pod = (Engine::Podman, PathBuf::from(r"C:\p\podman.exe"));
        assert_eq!(docker_backend("auto", Some(&pod), true), Docker::Wsl);
        assert_eq!(docker_backend("auto", Some(&pod), false), Docker::Windows(Engine::Podman, pod.1.clone()));
        assert_eq!(docker_backend("windows", Some(&pod), true), Docker::Windows(Engine::Podman, pod.1.clone()));
    }

    #[test]
    fn rancher_and_editors() {
        assert!(rancher_containerd(r#"{"version":10,"containerEngine":{"allowedImages":{"enabled":false,"patterns":[]},"name":"containerd"}}"#));
        assert!(!rancher_containerd(r#"{"containerEngine":{"name":"moby"},"x":"containerd"}"#));
        assert!(!rancher_containerd("") && !rancher_containerd(r#"{"x":"containerd"}"#));
        assert!(in_rancher(Path::new(r"C:\Users\eu\AppData\Local\Programs\Rancher Desktop\resources\resources\win32\bin\nerdctl.exe")));
        assert!(!in_rancher(Path::new(r"C:\nerdctl\nerdctl.exe")));
        assert!(in_rancher(Path::new(r"C:\Users\eu\scoop\apps\rancher-desktop\current\nerdctl.exe")));
        let dir = std::env::temp_dir().join(format!("env-rancher-{}", std::process::id()));
        let (local, roaming) = (dir.join("l"), dir.join("r"));
        for (d, text) in [(&local, "novo"), (&roaming, "antigo")] {
            std::fs::create_dir_all(d.join("rancher-desktop")).unwrap();
            std::fs::write(d.join(r"rancher-desktop\settings.json"), text).unwrap();
        }
        assert_eq!(rancher_settings(Some(&local), Some(&roaming)).as_deref(), Some("novo"));
        assert_eq!(rancher_settings(Some(&dir), Some(&roaming)).as_deref(), Some("antigo"));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(EditorKind::from_key("rider").map(EditorKind::name), Some("Rider"));
        assert_eq!(EditorKind::from_key("auto"), None);
        // Toolbox 1 e 2 na mesma máquina: cada IDE uma vez.
        let root = std::env::temp_dir().join(format!("devland-editors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for f in [r"Programs\GoLand\bin\goland64.exe", r"JetBrains\Toolbox\apps\Goland\ch-0\223.1\bin\goland64.exe", r"Programs\Microsoft VS Code Insiders\Code - Insiders.exe"] {
            std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            std::fs::write(root.join(f), "").unwrap();
        }
        assert_eq!(editors(Some(&root), None).iter().map(|e| e.kind.key()).collect::<Vec<_>>(), ["vscode-insiders", "goland"]);
        let _ = std::fs::remove_dir_all(&root);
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
        assert!(is_engine_distro("podman-net-usermode") && is_engine_distro("podman-machine-default") && is_engine_distro("Podman-Machine-dev") && is_engine_distro("docker-desktop"));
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
