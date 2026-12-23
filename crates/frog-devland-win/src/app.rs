//! Identidade da instância (`--instance <nome>`): nome do app e tudo o que deriva dele (pastas, mutex,
//! valor do Run, AUMID, nome do MCP). Sem `--instance`, o de sempre (`frog-devland`). Sem `unsafe`.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static NAME: OnceLock<Option<String>> = OnceLock::new();

/// Nome de instância aceito: 1–16 de `[a-z0-9-]`, começando com letra.
pub fn valid_instance(n: &str) -> bool {
    (1..=16).contains(&n.len()) && n.starts_with(|c: char| c.is_ascii_lowercase()) && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Fixa a instância (uma vez, no início do `main`, antes de qualquer pasta). Inválida = erro.
pub fn set_instance(n: Option<&str>) -> Result<(), String> {
    if let Some(n) = n.filter(|n| !valid_instance(n)) {
        return Err(format!("instância inválida: {n:?} (1–16 de a-z, 0-9 e -)"));
    }
    NAME.set(n.map(str::to_owned)).map_err(|_| "instância já definida".to_owned())
}

/// Nome da instância (`None` = a padrão).
pub fn instance() -> Option<&'static str> {
    NAME.get_or_init(|| None).as_deref()
}

/// É a instância padrão (a do usuário)?
pub fn is_default() -> bool {
    instance().is_none()
}

/// O `.exe` deste processo, com os links resolvidos: o do winget abre pelo atalho em `WinGet\Links`, e ao lado do
/// link não estão os outros exes nem o caminho que vale gravar. Sem `\\?\`. Calculado uma vez.
pub fn exe() -> std::io::Result<PathBuf> {
    static E: OnceLock<Option<PathBuf>> = OnceLock::new();
    E.get_or_init(|| std::env::current_exe().ok().map(|p| resolve_link(&p))).clone().ok_or_else(|| std::io::ErrorKind::NotFound.into())
}

/// `p`, ou o arquivo para onde ele aponta, se for um link. O caminho sem link fica como veio (unidade mapeada
/// não vira UNC).
fn resolve_link(p: &Path) -> PathBuf {
    if !std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
        return p.to_path_buf();
    }
    let Ok(real) = p.canonicalize() else { return p.to_path_buf() };
    match real.to_string_lossy().strip_prefix(r"\\?\") {
        Some(s) if !s.starts_with(r"UNC\") => PathBuf::from(s),
        _ => p.to_path_buf(),
    }
}

/// Id do pacote no winget (`scripts/winget-manifest.ps1`).
pub const WINGET_ID: &str = "niloodev.FrogDevland";

/// Este exe foi instalado pelo winget? Quem atualiza é ele: pela pasta padrão dele ou, com outra (`--location`),
/// pelo registro de programas instalados.
pub fn is_winget(exe: &Path) -> bool {
    use crate::registry::{Hive, string_value};
    // Nome que o winget dá à chave de um pacote portátil: `<id>_<origem>`.
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{WINGET_ID}_Microsoft.Winget.Source_8wekyb3d8bbwe");
    let here = |h| string_value(h, &key, Some("InstallLocation")).zip(exe.parent()).is_some_and(|(d, p)| d.trim_end_matches('\\').eq_ignore_ascii_case(&p.to_string_lossy()));
    in_winget_packages(exe) || here(Hive::User) || here(Hive::Machine)
}

/// `…\WinGet\Packages\…`. Puro.
fn in_winget_packages(exe: &Path) -> bool {
    let c: Vec<_> = exe.components().map(|c| c.as_os_str().to_ascii_lowercase()).collect();
    c.windows(2).any(|w| w[0] == "winget" && w[1] == "packages")
}

/// O exe de agora é uma instalação de verdade da instância padrão: só ela pode atualizar sozinha os caminhos que
/// o app gravou fora dele (Run, status line). `helper` = um exe do pacote, que precisa estar ao lado (aberto de
/// dentro do zip, o Explorer extrai só um). Bloqueia (disco).
pub fn installed(helper: &str) -> bool {
    let Ok(exe) = exe() else { return false };
    // O caminho real de uma unidade de rede mapeada começa com `\\?\UNC\`.
    let network = exe.canonicalize().map_or(true, |p| p.to_string_lossy().starts_with(r"\\?\UNC\"));
    is_default() && !cfg!(debug_assertions) && !network && lasting_dir(&exe, &std::env::temp_dir()) && exe.with_file_name(helper).is_file()
}

/// A pasta do `exe` não é temporária nem a saída do cargo (`target\debug`, `target\release`). Puro.
fn lasting_dir(exe: &Path, temp: &Path) -> bool {
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_ascii_lowercase()).collect::<Vec<_>>();
    let (e, t) = (parts(exe), parts(temp));
    let cargo = e.windows(2).any(|w| w[0] == "target" && (w[1] == "debug" || w[1] == "release"));
    !cargo && !e.starts_with(&t)
}

/// Nome base do app (pasta da instância padrão; o `frog-devland-config` repete o literal, sem depender daqui).
pub const BASE_NAME: &str = "frog-devland";

/// `frog-devland` ou `frog-devland-<instância>`: pastas, nome do MCP registrado nos agentes.
pub fn app_name() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| suffixed(BASE_NAME, "-"))
}

fn suffixed(base: &str, sep: &str) -> String {
    match instance() {
        Some(n) => format!("{base}{sep}{n}"),
        None => base.to_owned(),
    }
}

/// Mutex da instância única (`Local\` é posto por `instance::acquire`).
pub fn mutex_name() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| suffixed("devland-ilhas", "-"))
}

/// Valor em `HKCU\…\Run`.
pub fn run_name() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| suffixed("FrogDevland", "-"))
}

/// AppUserModelID dos toasts.
pub fn aumid() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| suffixed("FrogDevland.Ilhas", "."))
}

/// Nome de exibição (toasts, títulos).
pub fn display_name() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| match instance() {
        Some(n) => format!("Frog Devland ({n})"),
        None => "Frog Devland".to_owned(),
    })
}

/// ` --instance <nome>` fora da instância padrão, para comandos que o app grava (status line): o exe
/// chamado pelo agente grava na pasta da instância certa.
pub fn instance_suffix() -> String {
    instance().map(|n| format!(" --instance {n}")).unwrap_or_default()
}

/// `%APPDATA%\<app>` (config, tarefas, dados que seguem o usuário).
pub fn roaming_dir() -> Option<PathBuf> {
    crate::system::roaming_app_data().map(|d| d.join(app_name()))
}

/// `%LOCALAPPDATA%\<app>` (log, índices, config dos agentes).
pub fn local_dir() -> Option<PathBuf> {
    crate::system::local_app_data().map(|d| d.join(app_name()))
}

/// Marcador do lar do Wooglet (o lar só é usado se for dele).
pub const SWAMP_MARKER: &str = r".wooglet\lar.json";

/// Lar padrão do Wooglet: o antigo `%USERPROFILE%\swamp` se já for dele (instância padrão), senão
/// `%USERPROFILE%\.<app>\swamp`. Decidido uma vez (o mesmo lar a execução toda; sem disco a cada chamada).
pub fn swamp_home() -> Option<PathBuf> {
    static H: OnceLock<Option<PathBuf>> = OnceLock::new();
    H.get_or_init(|| crate::system::user_profile().map(|p| pick_swamp_home(p, is_default(), app_name()))).clone()
}

/// Puro (testável): a escolha do lar padrão.
pub fn pick_swamp_home(profile: &Path, default_instance: bool, app: &str) -> PathBuf {
    let legacy = profile.join("swamp");
    if default_instance && legacy.join(SWAMP_MARKER).is_file() {
        return legacy;
    }
    profile.join(format!(".{app}")).join("swamp")
}

/// `--instance <nome>` dos argumentos (o último vence); `Err` se faltar o valor.
pub fn instance_arg(args: &[String]) -> Result<Option<String>, String> {
    let mut out = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--instance" {
            out = Some(it.next().ok_or("--instance sem nome")?.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lasting_folder_counts_as_installed() {
        let temp = Path::new(r"C:\Users\eu\AppData\Local\Temp");
        for ok in [r"C:\Users\eu\frog-devland-v2\frog-devland.exe", r"D:\target\frog-devland.exe"] {
            assert!(lasting_dir(Path::new(ok), temp), "{ok}");
        }
        for bad in [r"C:\src\frog\target\release\frog-devland.exe", r"C:\src\Target\Debug\frog-devland.exe", r"c:\users\EU\appdata\local\temp\Temp1_frog.zip\frog-devland.exe"] {
            assert!(!lasting_dir(Path::new(bad), temp), "{bad}");
        }
        assert!(!installed("nao-existe.exe"), "build de teste");
    }

    #[test]
    fn winget_and_links() {
        assert!(in_winget_packages(Path::new(r"C:\Users\eu\AppData\Local\Microsoft\WinGet\Packages\Niloo.FrogDevland_x\frog-devland.exe")));
        assert!(!in_winget_packages(Path::new(r"C:\Users\eu\winget\frog-devland.exe")));
        let me = std::env::current_exe().unwrap();
        assert_eq!(resolve_link(&me), me, "sem link: o caminho como veio");
        // Criar link pede o modo de desenvolvedor ou admin: sem isso, só a parte acima.
        let link = std::env::temp_dir().join(format!("devland-link-{}.exe", std::process::id()));
        if std::os::windows::fs::symlink_file(&me, &link).is_ok() {
            let r = resolve_link(&link);
            let _ = std::fs::remove_file(&link);
            assert_eq!(r.file_name(), me.file_name());
            assert!(!r.to_string_lossy().starts_with(r"\\?\"), "{r:?}");
        }
    }

    #[test]
    fn names() {
        assert!(valid_instance("dev"));
        assert!(valid_instance("dev-2"));
        assert!(!valid_instance(""));
        assert!(!valid_instance("Dev"));
        assert!(!valid_instance("2dev"));
        assert!(!valid_instance("../x"));
        assert!(!valid_instance("a-very-long-instance-name"));
    }

    #[test]
    fn swamp_home_new_and_legacy() {
        let base = std::env::temp_dir().join(format!("devland-app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        assert_eq!(pick_swamp_home(&base, true, "frog-devland"), base.join(".frog-devland").join("swamp"));
        std::fs::create_dir_all(base.join(r"swamp\.wooglet")).unwrap();
        std::fs::write(base.join("swamp").join(SWAMP_MARKER), "{}").unwrap();
        assert_eq!(pick_swamp_home(&base, true, "frog-devland"), base.join("swamp"));
        // Instância de teste nunca usa o lar antigo do usuário.
        assert_eq!(pick_swamp_home(&base, false, "frog-devland-dev"), base.join(".frog-devland-dev").join("swamp"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn args() {
        let a = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(instance_arg(&a(&["--config", "x"])), Ok(None));
        assert_eq!(instance_arg(&a(&["--instance", "dev"])), Ok(Some("dev".into())));
        assert!(instance_arg(&a(&["--instance"])).is_err());
    }
}
