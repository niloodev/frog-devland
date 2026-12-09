//! Apps na bandeja (área de notificação) agora: os que o Windows 11 registrou em
//! `NotifyIconSettings` (todo app que já pôs ícone ali) cruzados com os processos rodando (caminho
//! completo conferido). Não há API pública para listar os ícones atuais nem abrir o menu de cada um.
use std::path::PathBuf;

/// Teto de apps devolvidos.
const MAX_APPS: usize = 32;
/// Validade do cache do registro.
const REG_TTL: std::time::Duration = std::time::Duration::from_secs(30);

/// App rodando com ícone registrado na bandeja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayApp {
    /// Processo (o primeiro achado com esse `.exe`).
    pub pid: u32,
    /// Executável.
    pub exe: PathBuf,
    /// App empacotado (`WindowsApps`): não abre pelo `.exe` nem pela pasta.
    pub packaged: bool,
}

/// `{GUID}\resto` → pasta conhecida + resto; caminho comum passa direto. Puro exceto a pasta conhecida.
fn resolve(raw: &str) -> Option<PathBuf> {
    let Some(rest) = raw.strip_prefix('{') else { return Some(PathBuf::from(raw)) };
    let (guid, tail) = rest.split_once('}')?;
    let base = crate::system::known(&windows::core::GUID::try_from(guid).ok()?)?;
    Some(base.join(tail.trim_start_matches('\\')))
}

/// Caminhos registrados (`NotifyIconSettings`), em cache por [`REG_TTL`]: a lista é relida a cada mudança
/// de janela, mas o registro quase nunca muda (app novo na bandeja).
fn registered() -> Vec<PathBuf> {
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, Vec<PathBuf>)>> = std::sync::Mutex::new(None);
    let mut c = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, v)) = c.as_ref()
        && at.elapsed() < REG_TTL
    {
        return v.clone();
    }
    let v: Vec<PathBuf> = crate::registry::tray_executables().iter().filter_map(|r| resolve(r)).collect();
    *c = Some((std::time::Instant::now(), v.clone()));
    v
}

/// `a` e `b` são o mesmo caminho (sem diferenciar maiúsculas). Puro.
fn same_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    a.as_os_str().to_string_lossy().eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
}

/// Apps da bandeja rodando, sem os `.exe` em `skip` (ex.: já têm janela na barra), sem este e sem o
/// `explorer.exe` (o próprio shell).
/// Bloqueia (registro, snapshot): fora da UI.
pub fn running(skip: &[PathBuf]) -> Vec<TrayApp> {
    let registered = registered();
    if registered.is_empty() {
        return Vec::new();
    }
    let me = std::process::id();
    let mut out: Vec<TrayApp> = Vec::new();
    for (pid, name) in crate::procs::snapshot() {
        if out.len() >= MAX_APPS || pid == me || name.eq_ignore_ascii_case("explorer.exe") {
            continue;
        }
        // Barato primeiro: só abre o processo se o nome bate com algum registrado.
        if !registered.iter().any(|r| r.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&name))) {
            continue;
        }
        let Some(exe) = crate::procs::exe_of(pid) else { continue };
        let seen = |p: &PathBuf| same_path(p, &exe);
        if out.iter().any(|a| seen(&a.exe)) || skip.iter().any(seen) || !registered.iter().any(seen) {
            continue;
        }
        let packaged = exe.as_os_str().to_string_lossy().to_ascii_lowercase().contains(r"\windowsapps\");
        out.push(TrayApp { pid, exe, packaged });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_known_folder_prefix() {
        // FOLDERID_System.
        let p = resolve(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\SecurityHealthSystray.exe").expect("pasta do sistema");
        assert!(p.ends_with("SecurityHealthSystray.exe") && p.is_absolute());
        assert_eq!(resolve(r"C:\x\y.exe"), Some(PathBuf::from(r"C:\x\y.exe")));
        assert_eq!(resolve("{nao-e-guid}\\x.exe"), None);
    }

    #[test]
    fn live_running_is_sane() {
        let v = running(&[]);
        assert!(v.len() <= MAX_APPS && v.iter().all(|a| a.exe.is_absolute() && a.pid != std::process::id()));
        eprintln!("bandeja: {:?}", v.iter().map(|a| &a.exe).collect::<Vec<_>>());
    }
}
