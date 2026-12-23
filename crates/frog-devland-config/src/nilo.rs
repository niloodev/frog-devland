//! `[dev]` (antigo `[nilo]`): ilha Dev (WSL, sistema, Docker, Android, projetos).
use serde::Deserialize;

/// Configuração da ilha Dev. Caminhos vazios = detectar (ou, em `projects*`, esconder o lado).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Nilo {
    /// Distro do WSL (nome do `wsl -l`): cartão, Docker (`wsl -d`) e pastas. Vazio = a padrão do WSL.
    pub distro: String,
    /// Perfil do Windows Terminal do WSL.
    pub terminal_profile: String,
    /// Perfil do Windows Terminal do MSYS (vazio = sem botão MSYS).
    pub msys_profile: String,
    /// Pasta de projetos no Windows (absoluta; ou `\\wsl.localhost\<distro>\…`, lida só com o WSL ligado).
    pub projects: String,
    /// Pasta de projetos dentro da distro (caminho Linux absoluto, ex.: `/home/eu/projetos`).
    pub projects_wsl: String,
    /// Android SDK (vazio = `%LOCALAPPDATA%\Android\Sdk`).
    pub android_sdk: String,
    /// Pasta do Android Studio (vazio = `Program Files\Android\Android Studio`).
    pub android_studio: String,
    /// `Code.exe` do VS Code (vazio = instalação do usuário).
    pub vscode: String,
    /// Editor que abre os projetos: `auto` (VS Code, ou o 1º que existir) ou uma chave de `EDITOR_VALUES`.
    pub editor: String,
    /// `claude.exe` do Claude Code (vazio = PATH, `~\.local\bin` ou MSYS).
    pub claude: String,
    /// Notificações do Windows (container caiu, emulador pronto, WSL desligou).
    pub notify: bool,
    /// WSL: `auto` (usa se estiver instalado) | `off` (esconde tudo do WSL).
    pub wsl: String,
    /// Onde estão os containers: `auto` | `windows` (Docker Desktop, Podman, Rancher) | `wsl` (na distro) | `off`.
    pub docker: String,
    /// Terminal: `auto` (Windows Terminal se houver, senão console) | `wt` | `console`.
    pub terminal: String,
}

impl Default for Nilo {
    fn default() -> Self {
        Self {
            distro: String::new(),
            terminal_profile: String::new(),
            msys_profile: String::new(),
            projects: String::new(),
            projects_wsl: String::new(),
            android_sdk: String::new(),
            android_studio: String::new(),
            vscode: String::new(),
            editor: "auto".into(),
            claude: String::new(),
            notify: true,
            wsl: "auto".into(),
            docker: "auto".into(),
            terminal: "auto".into(),
        }
    }
}

/// Nome seguro para virar argumento (`wsl -d <nome>`): começa com letra/dígito (não vira opção `-x`);
/// depois letras, dígitos, espaço, `._-()`; 1–64.
fn valid_name(s: &str) -> bool {
    valid_with(s, " ._-()")
}

/// Perfil do Windows Terminal: como [`valid_name`], mais `/` ("MSYS / MSYS2"). Sem `;` (separador do `wt`).
fn valid_profile(s: &str) -> bool {
    valid_with(s, " ._-()/")
}

fn valid_with(s: &str, extra: &str) -> bool {
    (1..=64).contains(&s.chars().count())
        && s.chars().next().is_some_and(char::is_alphanumeric)
        && s.trim() == s
        && s.chars().all(|c| c.is_alphanumeric() || extra.contains(c))
}

/// Caminho Windows absoluto com letra de unidade (`C:\…`), até 260, sem `..` nem `"<>|?*;` ou controle
/// (vira argumento de `wt`/`Code`).
pub(crate) fn valid_win_path(s: &str) -> bool {
    let b = s.as_bytes();
    s.len() <= 260
        && b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/')
        && !s[2..].contains(['"', '<', '>', '|', '?', '*', ';', ':'])
        && !s.chars().any(char::is_control)
        && !s.split(['\\', '/']).any(|p| p == "..")
}

/// `\\wsl.localhost\<distro>\…` ou `\\wsl$\<distro>\…` (prefixo sem diferenciar maiúsculas, barras de
/// qualquer lado) → (distro, caminho Linux sem a barra do fim; `/` na raiz). Distro vazia = `None`. Só
/// separa: quem usa valida. Puro.
pub fn split_wsl_unc(s: &str) -> Option<(String, String)> {
    let n = s.replace('/', "\\");
    let rest = [r"\\wsl.localhost\", r"\\wsl$\"].iter().find_map(|p| n.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &n[p.len()..]))?;
    let (distro, path) = rest.split_once('\\').unwrap_or((rest, ""));
    if distro.is_empty() {
        return None;
    }
    Some((distro.to_owned(), format!("/{}", path.trim_matches('\\').replace('\\', "/"))))
}

/// Pasta do WSL vista pelo Windows ([`split_wsl_unc`]): distro como em [`valid_name`], resto sem `..` nem
/// `"<>|?*;:` ou controle, até 260.
pub(crate) fn valid_wsl_unc(s: &str) -> bool {
    let Some((distro, path)) = split_wsl_unc(s) else { return false };
    s.len() <= 260
        && valid_name(&distro)
        && !path.contains(['"', '<', '>', '|', '?', '*', ';', ':'])
        && !s.chars().any(char::is_control)
        && !path.split('/').any(|p| p == "..")
}

/// Caminho Linux absoluto, até 260, sem `..`, `\` ou `:*?"<>|;` e controle (vira `\\wsl.localhost\…`).
fn valid_linux_path(s: &str) -> bool {
    s.len() <= 260
        && s.starts_with('/')
        && !s.split('/').any(|p| p == "..")
        && !s.contains(['\\', ';', ':', '*', '?', '"', '<', '>', '|'])
        && !s.chars().any(char::is_control)
}

impl Nilo {
    pub(crate) fn validate(&self, errs: &mut Vec<String>) {
        const NAME: &str = "comece com letra/dígito; use letras, dígitos, espaço e ._-() (1–64)";
        if !self.distro.is_empty() && !valid_name(&self.distro) {
            errs.push(format!("dev.distro: {NAME}"));
        }
        if !self.terminal_profile.is_empty() && !valid_profile(&self.terminal_profile) {
            errs.push(format!("dev.terminal_profile: {NAME} (e /)"));
        }
        if !self.msys_profile.is_empty() && !valid_profile(&self.msys_profile) {
            errs.push(format!("dev.msys_profile: {NAME} (e /)"));
        }
        // `projects` também pode ser uma pasta do WSL vista pelo Windows (`\\wsl.localhost\<distro>\…`).
        if !(self.projects.is_empty() || valid_win_path(&self.projects) || valid_wsl_unc(&self.projects)) {
            errs.push("dev.projects: caminho absoluto do Windows (ex.: C:\\pasta) ou \\\\wsl.localhost\\<distro>\\pasta".into());
        }
        for (k, v) in [("android_sdk", &self.android_sdk), ("android_studio", &self.android_studio)] {
            if !v.is_empty() && !valid_win_path(v) {
                errs.push(format!("dev.{k}: caminho absoluto do Windows (ex.: C:\\pasta)"));
            }
        }
        let exe_ok = |s: &str| valid_win_path(s) && s.to_ascii_lowercase().ends_with(".exe");
        if !(self.vscode.is_empty() || exe_ok(&self.vscode)) {
            errs.push("dev.vscode: caminho absoluto do Code.exe".into());
        }
        if !(self.claude.is_empty() || exe_ok(&self.claude)) {
            errs.push("dev.claude: caminho absoluto do claude.exe".into());
        }
        if !self.projects_wsl.is_empty() && !valid_linux_path(&self.projects_wsl) {
            errs.push("dev.projects_wsl: caminho Linux absoluto (ex.: /home/eu/projetos)".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid_name("Ubuntu"));
        assert!(valid_name("Ubuntu-22.04"));
        assert!(valid_name("Ubuntu (WSL)"));
        assert!(!valid_name(""));
        assert!(!valid_name("a\"b"));
        assert!(!valid_name("x & calc"));
        assert!(!valid_name(" lead"));
        assert!(!valid_name("-x"));
        assert!(!valid_name("--help"));
        assert!(!valid_name("a/b"), "distro sem barra");
        assert!(valid_profile("MSYS / MSYS2"));
        assert!(!valid_profile("a;b"), "; separa comandos no wt");
    }

    #[test]
    fn claude_exe_path() {
        let errs = |c: &str| {
            let mut e = Vec::new();
            Nilo { claude: c.into(), ..Nilo::default() }.validate(&mut e);
            e.iter().any(|x| x.starts_with("dev.claude"))
        };
        assert!(!errs(""), "vazio = detectar");
        assert!(!errs(r"C:\Users\eu\.local\bin\claude.exe"));
        assert!(errs("claude.exe"), "relativo");
        assert!(errs(r"C:\a\claude.bat"), "só .exe");
    }

    #[test]
    fn paths() {
        assert!(valid_win_path(r"C:\Users\eu\projects"));
        assert!(!valid_win_path(r"\\server\share"));
        assert!(!valid_win_path("projects"));
        assert!(!valid_win_path(r"C:\a\..\b"));
        assert!(!valid_win_path(r"C:\a;b"));
        assert!(!valid_linux_path("/home/a:b"));
        assert!(valid_linux_path("/home/eu/projects-wsl"));
        assert!(!valid_linux_path("/home/../etc"));
        assert!(!valid_linux_path("home/eu"));
    }

    #[test]
    fn wsl_unc_projects() {
        assert!(valid_wsl_unc(r"\\wsl.localhost\Ubuntu\home\eu\projetos"));
        assert!(valid_wsl_unc(r"\\wsl$\Ubuntu-22.04\home\eu"));
        assert!(valid_wsl_unc("//wsl.localhost/Ubuntu/home/eu"));
        assert!(valid_wsl_unc(r"\\wsl.localhost\Ubuntu"), "a raiz da distro");
        assert!(!valid_wsl_unc(r"\\wsl.localhost\Ubuntu\home\..\etc"), "sem ..");
        assert!(!valid_wsl_unc(r"\\wsl.localhost\Ubuntu\a;b"), "; separa comandos no wt");
        assert!(!valid_wsl_unc(r#"\\wsl.localhost\Ubuntu\a"b"#));
        assert!(!valid_wsl_unc(r"\\wsl.localhost\-x\a"), "distro não vira opção");
        assert!(!valid_wsl_unc(r"\\wsl.localhost\\a"), "distro vazia");
        assert!(!valid_wsl_unc(r"\\server\share\a"), "outro servidor");
        assert!(valid_wsl_unc(r"\\WSL.LOCALHOST\Ubuntu\x"), "prefixo sem diferenciar maiúsculas");
        let errs = |p: &str| {
            let mut e = Vec::new();
            Nilo { projects: p.into(), ..Nilo::default() }.validate(&mut e);
            e.iter().any(|x| x.starts_with("dev.projects"))
        };
        assert!(!errs(r"\\wsl.localhost\Ubuntu\home\eu\p"));
        assert!(!errs(r"C:\p"));
        assert!(errs(r"\\server\share"), "o resto continua recusado");
        let mut e = Vec::new();
        Nilo { android_sdk: r"\\wsl.localhost\Ubuntu\sdk".into(), ..Nilo::default() }.validate(&mut e);
        assert!(!e.is_empty(), "só projects aceita UNC do WSL");
    }

    #[test]
    fn wsl_unc_split() {
        let s = |x: &str| split_wsl_unc(x);
        assert_eq!(s(r"\\wsl.localhost\Ubuntu\home\eu\p\"), Some(("Ubuntu".into(), "/home/eu/p".into())));
        assert_eq!(s("//wsl$/Ubuntu"), Some(("Ubuntu".into(), "/".into())));
        assert_eq!(s(r"\\Wsl$\ubuntu\home"), Some(("ubuntu".into(), "/home".into())));
        assert_eq!(s(r"C:\x"), None);
        assert_eq!(s(r"\\wsl.localhost\"), None);
        assert_eq!(s(r"\\wsl.localhost\\a"), None, "distro vazia");
        assert_eq!(s(r"\\wsl.localhostX\Ubuntu"), None);
    }
}
