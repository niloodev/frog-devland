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


/// O Windows está com as animações ligadas (Configurações › Acessibilidade › Efeitos de animação,
/// `SPI_GETCLIENTAREAANIMATION`). Na falha, `true` (o mesmo padrão do Chromium).
pub fn animations_enabled() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows::core::BOOL(1);
    // SAFETY: `pvParam` aponta para um BOOL vivo, que é o que esta ação escreve.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    ok.is_err() || on.as_bool()
}

/// Data local de hoje `(ano, mês, dia)` (`GetLocalTime`: fuso e horário de verão do Windows).
pub fn today() -> (u16, u8, u8) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: consulta pura; devolve a struct por valor.
    let t = unsafe { GetLocalTime() };
    (t.wYear, t.wMonth as u8, t.wDay as u8)
}

/// Hora local de um instante Unix (segundos), com o fuso e o horário de verão do Windows naquela data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

/// [`LocalTime`] de `secs` (Unix). `None` antes de 1970 ou se a conversão falhar.
pub fn local_time(secs: i64) -> Option<LocalTime> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    // FILETIME: intervalos de 100 ns desde 1601-01-01 (11 644 473 600 s antes de 1970).
    let ticks = u64::try_from(secs).ok()?.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: structs locais passadas por referência; as duas funções só leem a entrada e escrevem a saída.
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
    }
    Some(LocalTime { year: local.wYear, month: local.wMonth as u8, day: local.wDay as u8, hour: local.wHour as u8, minute: local.wMinute as u8 })
}

/// `n` bytes aleatórios do gerador do sistema (`BCryptGenRandom`), em hexadecimal (token do MCP).
pub fn random_hex(n: usize) -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    let mut buf = vec![0u8; n.clamp(1, 64)];
    // SAFETY: `buf` é local e gravável no tamanho do slice; sem handle de algoritmo (o preferido do sistema).
    let ok = unsafe { BCryptGenRandom(None, &mut buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok();
    ok.then(|| buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// Idioma da interface do Windows do usuário (ex.: `pt-BR`, `en-US`), não o formato regional:
/// `GetUserDefaultUILanguage` + `LCIDToLocaleName`. Calculado uma vez.
pub fn locale_name() -> Option<&'static str> {
    static L: OnceLock<Option<String>> = OnceLock::new();
    L.get_or_init(|| {
        use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
        let mut buf = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
        // SAFETY: `GetUserDefaultUILanguage` só lê; `LCIDToLocaleName` escreve no buffer local até o tamanho
        // dado e devolve o comprimento com o 0 final (0 = erro).
        let n = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut buf), 0) } as usize;
        (n > 1).then(|| String::from_utf16_lossy(&buf[..(n - 1).min(buf.len())]))
    })
    .as_deref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_converts() {
        let t = local_time(1_700_000_000).expect("data válida");
        // 2023-11-14 22:13 UTC: em qualquer fuso cai em 14 ou 15 de novembro.
        assert!(t.year == 2023 && t.month == 11 && (14..=15).contains(&t.day));
        assert!(local_time(-1).is_none());
    }
}
