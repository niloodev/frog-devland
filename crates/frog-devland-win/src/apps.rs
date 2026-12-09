//! Apps abertos na barra do Windows (janelas de topo com o mesmo filtro da barra) e as ações de janela do
//! menu (frente, minimizar, maximizar, restaurar, fechar). Toda ação revalida o HWND: vivo e do mesmo
//! processo (handle reaproveitado não é tocado). Mudanças chegam por `winevents::Event::Windows`.
use crate::RawHwnd;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, PostMessageW, SC_CLOSE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
    SetForegroundWindow, ShowWindowAsync, WM_SYSCOMMAND, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

/// Teto de janelas listadas.
const MAX_WINDOWS: usize = 64;
/// Teto do título (caracteres).
const MAX_TITLE: usize = 256;

/// Janela de app na barra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppWindow {
    /// HWND (opaco; só volta às funções deste módulo, que revalidam).
    pub hwnd: RawHwnd,
    /// Processo dono da janela (para revalidar; num app UWP é o `ApplicationFrameHost`).
    pub wpid: u32,
    /// Processo do app (UWP: o do conteúdo).
    pub pid: u32,
    /// Título.
    pub title: String,
    /// Executável do app.
    pub exe: Option<PathBuf>,
    /// Minimizada.
    pub minimized: bool,
    /// Maximizada.
    pub maximized: bool,
    /// App UWP/empacotado (moldura `ApplicationFrameWindow`): "nova janela" não se abre pelo `.exe`.
    pub uwp: bool,
}

/// Filtro da barra do Windows sobre os atributos de uma janela de topo. Puro.
pub fn is_taskbar_window(visible: bool, ex_style: u32, has_owner: bool, cloaked: bool, has_title: bool, shell: bool) -> bool {
    let app = ex_style & WS_EX_APPWINDOW.0 != 0;
    let tool = ex_style & WS_EX_TOOLWINDOW.0 != 0;
    let noact = ex_style & WS_EX_NOACTIVATE.0 != 0;
    visible && !cloaked && has_title && !shell && (app || (!tool && !has_owner && !noact))
}

fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 64];
    // SAFETY: consulta pura; buffer local.
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: consulta pura; `pid` local.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

fn title(h: HWND) -> String {
    // SAFETY: consultas puras; buffer local do tamanho informado.
    unsafe {
        let n = (GetWindowTextLengthW(h).max(0) as usize).min(MAX_TITLE);
        if n == 0 {
            return String::new();
        }
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(h, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..got.min(n)])
    }
}

/// Processo do conteúdo de uma moldura UWP (filho com outro PID), se houver.
fn uwp_content_pid(frame: HWND, frame_pid: u32) -> Option<u32> {
    struct Ctx {
        frame_pid: u32,
        found: u32,
    }
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: `lp` aponta para o `Ctx` vivo de `uwp_content_pid` durante toda a enumeração.
        let c = unsafe { &mut *(lp.0 as *mut Ctx) };
        let p = pid_of(h);
        if p != 0 && p != c.frame_pid {
            c.found = p;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut c = Ctx { frame_pid, found: 0 };
    // SAFETY: callback estático; `c` vive até a enumeração (síncrona) terminar.
    let _ = unsafe { EnumChildWindows(Some(frame), Some(each), LPARAM((&raw mut c) as isize)) };
    (c.found != 0).then_some(c.found)
}

/// Janelas que aparecem na barra, na ordem Z (sem as deste processo), até [`MAX_WINDOWS`].
pub fn list() -> Vec<AppWindow> {
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: `lp` aponta para o `Vec` vivo de `list` durante toda a enumeração (síncrona).
        let v = unsafe { &mut *(lp.0 as *mut Vec<HWND>) };
        v.push(h);
        BOOL(1)
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    // SAFETY: callback estático; `all` vive até a enumeração terminar.
    let _ = unsafe { EnumWindows(Some(each), LPARAM((&raw mut all) as isize)) };
    // SAFETY: consulta pura.
    let me = unsafe { GetCurrentProcessId() };
    let mut out = Vec::new();
    for h in all {
        if out.len() >= MAX_WINDOWS {
            break;
        }
        // SAFETY: consultas puras sobre HWND de terceiros (morto no meio → falha/0, janela ignorada).
        let (visible, ex, owner, cloaked) = unsafe {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            let owner = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.0.is_null());
            (IsWindowVisible(h).as_bool(), GetWindowLongPtrW(h, GWL_EXSTYLE) as u32, owner, cloaked != 0)
        };
        if !visible || cloaked {
            continue;
        }
        let wpid = pid_of(h);
        if wpid == 0 || wpid == me {
            continue;
        }
        let t = title(h);
        let class = class_name(h);
        let shell = class == "Progman" || class == "Shell_TrayWnd" || class == "WorkerW";
        if !is_taskbar_window(visible, ex, owner, cloaked, !t.is_empty(), shell) {
            continue;
        }
        let uwp = class == "ApplicationFrameWindow";
        let pid = if uwp { uwp_content_pid(h, wpid).unwrap_or(wpid) } else { wpid };
        // SAFETY: consultas puras.
        let (minimized, maximized) = unsafe { (IsIconic(h).as_bool(), IsZoomed(h).as_bool()) };
        out.push(AppWindow { hwnd: h.0 as RawHwnd, wpid, pid, title: t, exe: crate::procs::exe_of(pid), minimized, maximized, uwp });
    }
    out
}

/// HWND vivo e ainda do processo `wpid` (senão `None`: fechou ou o handle foi reaproveitado).
pub(crate) fn valid(raw: RawHwnd, wpid: u32) -> Option<HWND> {
    let h = HWND(raw as *mut core::ffi::c_void);
    // SAFETY: consulta pura.
    (unsafe { IsWindow(Some(h)) }.as_bool() && pid_of(h) == wpid).then_some(h)
}

/// `(minimizada, maximizada)` agora; `None` = a janela não existe mais.
pub fn state(raw: RawHwnd, wpid: u32) -> Option<(bool, bool)> {
    let h = valid(raw, wpid)?;
    // SAFETY: consultas puras sobre HWND revalidado.
    Some(unsafe { (IsIconic(h).as_bool(), IsZoomed(h).as_bool()) })
}

/// Ação de janela do menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOp {
    /// Trazer para frente (restaura se minimizada).
    Activate,
    /// Minimizar.
    Minimize,
    /// Maximizar.
    Maximize,
    /// Restaurar.
    Restore,
    /// Fechar (como "Fechar janela" da barra: `SC_CLOSE`; o app pode perguntar antes).
    Close,
}

/// Aplica `op` à janela `raw` (do processo `wpid`). `false` = a janela não existe mais.
pub fn apply(raw: RawHwnd, wpid: u32, op: WindowOp) -> bool {
    let Some(h) = valid(raw, wpid) else { return false };
    // SAFETY: HWND revalidado acima; `ShowWindowAsync`/`PostMessageW` não esperam a outra janela (app
    // travado não prende a thread); `SetForegroundWindow` é permitido: o clique na ilha é o último input.
    unsafe {
        match op {
            WindowOp::Activate => {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindowAsync(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
            }
            WindowOp::Minimize => {
                let _ = ShowWindowAsync(h, SW_MINIMIZE);
            }
            WindowOp::Maximize => {
                let _ = ShowWindowAsync(h, SW_MAXIMIZE);
            }
            WindowOp::Restore => {
                let _ = ShowWindowAsync(h, SW_RESTORE);
            }
            WindowOp::Close => {
                let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_filter() {
        let tool = WS_EX_TOOLWINDOW.0;
        let app = WS_EX_APPWINDOW.0;
        assert!(is_taskbar_window(true, 0, false, false, true, false), "janela comum");
        assert!(!is_taskbar_window(false, 0, false, false, true, false), "invisível");
        assert!(!is_taskbar_window(true, 0, false, true, true, false), "cloaked (outra área de trabalho)");
        assert!(!is_taskbar_window(true, tool, false, false, true, false), "tool window");
        assert!(!is_taskbar_window(true, 0, true, false, true, false), "com dono (diálogo)");
        assert!(is_taskbar_window(true, app | tool, true, false, true, false), "APPWINDOW força");
        assert!(!is_taskbar_window(true, 0, false, false, false, false), "sem título");
        assert!(!is_taskbar_window(true, 0, false, false, true, true), "shell");
    }

    #[test]
    fn live_list_is_sane() {
        let v = list();
        assert!(v.len() <= MAX_WINDOWS);
        assert!(v.iter().all(|w| !w.title.is_empty() && w.pid != std::process::id()));
        // Handle inexistente não é tocado.
        assert!(!apply(0, 1, WindowOp::Minimize));
    }
}
