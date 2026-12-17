//! Instância única via mutex nomeado (sessão local).
use std::os::windows::io::{FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// Posse do mutex; liberado no Drop (ou pelo SO se o processo morrer).
pub struct InstanceLock(#[allow(dead_code)] OwnedHandle);

/// Resultado de [`acquire`].
pub enum Acquired {
    /// Esta é a única instância.
    Mine(InstanceLock),
    /// Outra instância já tem o mutex.
    Taken,
    /// O Windows não criou o mutex (a mensagem diz por quê).
    Failed(String),
}

/// Tenta ser a única instância com `name` (prefixo `Local\` aplicado).
pub fn acquire(name: &str) -> Acquired {
    let name = HSTRING::from(format!(r"Local\{name}"));
    // SAFETY: nome válido; handle devolvido passa a ter dono RAII imediatamente. O `GetLastError` vem logo
    // depois do `CreateMutexW`, sem outra chamada da API no meio.
    unsafe {
        let h = match CreateMutexW(None, true, &name) {
            Ok(h) => h,
            Err(e) => return Acquired::Failed(e.message()),
        };
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let owned = OwnedHandle::from_raw_handle(h.0);
        if exists { Acquired::Taken } else { Acquired::Mine(InstanceLock(owned)) }
    }
}
