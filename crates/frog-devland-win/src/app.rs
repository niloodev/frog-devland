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
