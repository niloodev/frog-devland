//! Avisos entre processos do próprio app (eventos nomeados da sessão) e espera do fim de um processo: usados
//! só pela troca de versão (ADR 0008). Bloqueiam: fora da UI.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForMultipleObjects, WaitForSingleObject};
use windows::core::HSTRING;

/// Evento nomeado criado por este processo (`Local\`: só esta sessão).
pub struct Signal(OwnedHandle);

fn raw(h: &OwnedHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}

fn millis(d: Duration) -> u32 {
    // `u32::MAX` seria "para sempre".
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX - 1).min(u32::MAX - 1)
}

/// O que acordou [`Signal::wait_or_exit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Woke {
    /// O outro processo avisou.
    Signaled,
    /// O outro processo terminou sem avisar.
    Exited,
    /// O prazo venceu.
    Timeout,
}

impl Signal {
    /// Cria o evento `name` (use um nome imprevisível: [`crate::system::random_hex`]).
    pub fn create(name: &str) -> Result<Self, String> {
        // SAFETY: nome válido durante a chamada; o handle devolvido ganha dono RAII na hora.
        unsafe { CreateEventW(None, true, false, &HSTRING::from(format!(r"Local\{name}"))).map(|h| Self(OwnedHandle::from_raw_handle(h.0))) }.map_err(|e| e.message())
    }

    /// Dispara o evento `name` criado por outro processo; `false` se ele não existe mais.
    pub fn raise(name: &str) -> bool {
        // SAFETY: nome válido durante a chamada; o handle aberto fecha com o `OwnedHandle`.
        unsafe {
            let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(format!(r"Local\{name}"))) else { return false };
            let h = OwnedHandle::from_raw_handle(h.0);
            SetEvent(raw(&h)).is_ok()
        }
    }

    /// Espera o aviso, o fim do `child` ou o prazo, o que vier antes (o aviso vence um empate).
    pub fn wait_or_exit(&self, child: &std::process::Child, limit: Duration) -> Woke {
        // SAFETY: os dois handles vivem durante a espera (o do filho é do `Child`).
        let r = unsafe { WaitForMultipleObjects(&[raw(&self.0), HANDLE(child.as_raw_handle())], false, millis(limit)) };
        match r.0.wrapping_sub(WAIT_OBJECT_0.0) {
            0 => Woke::Signaled,
            1 => Woke::Exited,
            _ => Woke::Timeout,
        }
    }
}

/// Espera o processo `pid` terminar; `false` se o prazo vencer. Processo que não existe (mais) = `true`.
pub fn wait_pid(pid: u32, limit: Duration) -> bool {
    // SAFETY: só pede SYNCHRONIZE; o handle fecha com o `OwnedHandle`.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let h = OwnedHandle::from_raw_handle(h.0);
        WaitForSingleObject(raw(&h), millis(limit)) == WAIT_OBJECT_0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn ping(n: &str) -> std::process::Child {
        let exe = crate::system::windows_dir().unwrap().join(r"System32\ping.exe");
        Command::new(exe).args(["-n", n, "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap()
    }

    #[test]
    fn signal_exit_and_timeout() {
        let name = format!("devland-test-{}", crate::system::random_hex(8).unwrap());
        let s = Signal::create(&name).unwrap();
        let mut long = ping("30");
        assert_eq!(s.wait_or_exit(&long, Duration::from_millis(50)), Woke::Timeout);
        assert!(!wait_pid(long.id(), Duration::from_millis(50)), "ainda roda");
        assert!(Signal::raise(&name));
        assert_eq!(s.wait_or_exit(&long, Duration::from_secs(5)), Woke::Signaled);
        long.kill().unwrap();
        long.wait().unwrap();
        assert!(wait_pid(long.id(), Duration::from_secs(5)), "já terminou");
        drop(s);
        assert!(!Signal::raise(&name), "o evento morre com o dono");
        let s = Signal::create(&name).unwrap();
        let mut short = ping("1");
        assert_eq!(s.wait_or_exit(&short, Duration::from_secs(10)), Woke::Exited);
        short.wait().unwrap();
    }
}
