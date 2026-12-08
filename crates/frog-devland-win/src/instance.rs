//! Instância única via mutex nomeado (sessão local).
use std::os::windows::io::{FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// Posse do mutex; liberado no Drop (ou pelo SO se o processo morrer).
pub struct InstanceLock(#[allow(dead_code)] OwnedHandle);

/// `Some` se esta é a única instância com `name` (prefixo `Local\` aplicado).
pub fn acquire(name: &str) -> Option<InstanceLock> {
    let name = HSTRING::from(format!(r"Local\{name}"));
    // SAFETY: nome válido; handle devolvido passa a ter dono RAII imediatamente.
    unsafe {
        let h = CreateMutexW(None, true, &name).ok()?;
        let owned = OwnedHandle::from_raw_handle(h.0);
        (GetLastError() != ERROR_ALREADY_EXISTS).then_some(InstanceLock(owned))
    }
}
