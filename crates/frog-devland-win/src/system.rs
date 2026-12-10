//! Consultas do sistema: pastas do Windows pela API. Nada bloqueia.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

/// Pasta do Windows pela API (não por `%WINDIR%`, que o ambiente do processo pode trocar). Calculada
/// uma vez.
pub fn windows_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let mut buf = [0u16; 260];
        // SAFETY: escreve no buffer local até o tamanho dado; devolve o comprimento (0 = erro).
        let n = unsafe { GetSystemWindowsDirectoryW(Some(&mut buf)) } as usize;
        use std::os::windows::ffi::OsStringExt;
        (n > 0 && n < buf.len()).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
    })
    .as_deref()
}

/// Pasta conhecida (`SHGetKnownFolderPath`), não por variável de ambiente.
pub(crate) fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: a API devolve uma string alocada por ela, liberada aqui com CoTaskMemFree.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        use std::os::windows::ffi::OsStringExt;
        let s = std::ffi::OsString::from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(s))
    }
}

/// `%LOCALAPPDATA%` (`FOLDERID_LocalAppData`). Calculada uma vez.
pub fn local_app_data() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| known(&windows::Win32::UI::Shell::FOLDERID_LocalAppData)).as_deref()
}

/// `%APPDATA%` (`FOLDERID_RoamingAppData`). Calculada uma vez.
pub fn roaming_app_data() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| known(&windows::Win32::UI::Shell::FOLDERID_RoamingAppData)).as_deref()
}

/// Pasta do usuário (`FOLDERID_Profile`). Calculada uma vez.
pub fn user_profile() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| known(&windows::Win32::UI::Shell::FOLDERID_Profile)).as_deref()
}

/// Define `ICED_BACKEND` (o iced só lê o renderizador por ela). Chamar no início do `main`, antes do
/// iced e de qualquer thread que leia o ambiente; os filhos herdam a variável (inofensivo fora do iced).
pub fn set_iced_backend(v: &'static str) {
    // SAFETY: o risco do `set_var` é outra thread ler o ambiente ao mesmo tempo. No Windows ele usa
    // `SetEnvironmentVariableW` (serializado pelo sistema), e é chamado antes do iced. A única thread
    // possível nesse ponto, a do log, já recebeu o caminho pronto e só grava arquivo.
    unsafe { std::env::set_var("ICED_BACKEND", v) };
}

/// `Program Files` nativo (`FOLDERID_ProgramFiles`). Calculada uma vez.
pub fn program_files() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| known(&windows::Win32::UI::Shell::FOLDERID_ProgramFiles)).as_deref()
}

/// Data local de hoje `(ano, mês, dia)` (`GetLocalTime`: fuso e horário de verão do Windows).
pub fn today() -> (u16, u8, u8) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: consulta pura; devolve a struct por valor.
    let t = unsafe { GetLocalTime() };
    (t.wYear, t.wMonth as u8, t.wDay as u8)
}
