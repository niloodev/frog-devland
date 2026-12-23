//! FFI Win32 isolado do Frog Devland. Todo `unsafe` do projeto vive aqui.
//! Surfaces só são alteradas via [`SurfaceHwnd`] (validado: vivo e do nosso processo).
#![cfg(windows)]
#![deny(unsafe_op_in_unsafe_fn, clippy::undocumented_unsafe_blocks)]

pub mod app;
pub mod appicon;
pub mod apps;
pub mod clipboard;
pub mod crypto;
pub mod display;
pub mod dwm;
pub mod instance;
pub mod launch;
pub mod menu;
pub mod monitors;
pub mod net;
pub mod notify;
pub mod overlay;
pub mod procs;
pub mod registry;
pub mod services;
pub mod signal;
pub mod style;
pub mod sysinfo;
pub mod system;
pub mod tray;
pub mod tools;
pub mod winevents;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow};

/// HWND opaco, seguro para cruzar threads. Nunca usado direto para mutação.
pub type RawHwnd = isize;

/// HWND de uma janela viva **deste processo**. Única porta para estilo/DWM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceHwnd(HWND);

impl SurfaceHwnd {
    /// Valida `IsWindow` + PID dono == processo atual; `None` caso contrário.
    pub fn new(raw: RawHwnd) -> Option<Self> {
        let h = HWND(raw as *mut core::ffi::c_void);
        let mut pid = 0u32;
        // SAFETY: IsWindow/GetWindowThreadProcessId apenas consultam; `pid` é local válido.
        let ok = unsafe {
            IsWindow(Some(h)).as_bool()
                && GetWindowThreadProcessId(h, Some(&mut pid)) != 0
                && pid == GetCurrentProcessId()
        };
        ok.then_some(Self(h))
    }

    pub(crate) fn hwnd(self) -> HWND {
        self.0
    }

    /// Valor bruto (só para comparar com HWNDs vindos de callbacks; não dá acesso à janela).
    pub fn raw(self) -> RawHwnd {
        self.0.0 as RawHwnd
    }
}

// SAFETY: HWND é um identificador de sistema (não ponteiro desreferenciado em Rust);
// usar de outra thread é permitido pela API (chamadas são roteadas pelo SO).
unsafe impl Send for SurfaceHwnd {}
