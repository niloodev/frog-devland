//! Monitores e posicionamento das ilhas em cada um, em DIPs → px (DPI do monitor).
use crate::SurfaceHwnd;
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW,
    MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
use windows::core::BOOL;

/// Onde colocar uma ilha (na área de trabalho do monitor). Eixos de `align`: -1 início, 0 centro, 1 fim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Tamanho em DIPs `(w, h)`.
    pub size: (u32, u32),
    /// Alinhamento `(x, y)` em -1/0/1.
    pub align: (i8, i8),
    /// Deslocamento em DIPs a partir do ponto alinhado (positivo = direita/baixo).
    pub offset: (i32, i32),
}

fn scale(v: i32, dpi: u32) -> i32 {
    // Arredonda como o iced/winit.
    (i64::from(v) * i64::from(dpi) + 48).div_euclid(96).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Calcula o retângulo em px dentro de `r` (puro, testável).
pub fn compute(r: RECT, dpi: u32, p: Placement) -> RECT {
    let (aw, ah) = (r.right - r.left, r.bottom - r.top);
    let w = scale(i32::try_from(p.size.0).unwrap_or(i32::MAX), dpi).min(aw);
    let h = scale(i32::try_from(p.size.1).unwrap_or(i32::MAX), dpi).min(ah);
    let pos = |start: i32, avail: i32, len: i32, a: i8| match a {
        -1 => start,
        0 => start + (avail - len) / 2,
        _ => start + avail - len,
    };
    let x = pos(r.left, aw, w, p.align.0).saturating_add(scale(p.offset.0, dpi));
    let y = pos(r.top, ah, h, p.align.1).saturating_add(scale(p.offset.1, dpi));
    RECT { left: x, top: y, right: x.saturating_add(w), bottom: y.saturating_add(h) }
}

/// Um monitor: nome do dispositivo (`\\.\DISPLAYn`, chave estável enquanto conectado), área de
/// trabalho (px) e DPI efetivo.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// Nome do dispositivo.
    pub device: String,
    /// Área de trabalho (exclui a barra do Windows).
    pub work: RECT,
    /// DPI efetivo.
    pub dpi: u32,
    /// É o principal.
    pub primary: bool,
}

/// Dados de `mon` (`None` se sumiu).
fn info(mon: HMONITOR) -> Option<Monitor> {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let (mut dx, mut dy) = (96u32, 96u32);
    // SAFETY: consultas puras; `mi` é MONITORINFOEXW com `cbSize` certo (a API aceita o ponteiro do
    // cabeçalho); `dx`/`dy` são locais.
    unsafe {
        if !GetMonitorInfoW(mon, (&raw mut mi).cast::<MONITORINFO>()).as_bool() {
            return None;
        }
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
    Some(Monitor {
        device: String::from_utf16_lossy(&mi.szDevice[..n]),
        work: mi.monitorInfo.rcWork,
        dpi: dx.max(96),
        primary: mi.monitorInfo.dwFlags & 1 != 0, // MONITORINFOF_PRIMARY
    })
}

/// Monitores conectados: o principal primeiro, o resto da esquerda para a direita.
pub fn all() -> Vec<Monitor> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` é o `&mut Vec<HMONITOR>` passado abaixo, vivo durante a enumeração (síncrona).
        unsafe { (*(data.0 as *mut Vec<HMONITOR>)).push(m) };
        BOOL(1)
    }
    let mut hs: Vec<HMONITOR> = Vec::new();
    // SAFETY: enumeração síncrona; o ponteiro de `hs` só é usado dentro dela.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM((&raw mut hs) as isize));
    }
    let mut v: Vec<Monitor> = hs.into_iter().filter_map(info).collect();
    v.sort_by_key(|m| (!m.primary, m.work.left, m.work.top));
    v
}

/// Monitor `device` (`None` ou desconectado = principal).
pub fn target(device: Option<&str>) -> Option<Monitor> {
    if let Some(m) = device.and_then(|d| all().into_iter().find(|m| m.device == d)) {
        return Some(m);
    }
    // SAFETY: consulta pura.
    info(unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) })
}

/// Move/redimensiona `h` conforme `p` no monitor `device` (`None` = principal), sem ativar.
pub fn place(h: SurfaceHwnd, p: Placement, device: Option<&str>) -> windows::core::Result<()> {
    let m = target(device).ok_or_else(windows::core::Error::from_thread)?;
    let t = compute(m.work, m.dpi, p);
    // SAFETY: HWND validado (vivo, nosso); só posição/tamanho.
    unsafe {
        SetWindowPos(h.hwnd(), None, t.left, t.top, t.right - t.left, t.bottom - t.top, SWP_NOZORDER | SWP_NOACTIVATE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT { left: 0, top: 0, right: 2560, bottom: 1392 };

    #[test]
    fn island_top_right() {
        let p = Placement { size: (340, 420), align: (1, -1), offset: (-16, 16) };
        let r = compute(WORK, 96, p);
        assert_eq!((r.right, r.top, r.right - r.left), (2560 - 16, 16, 340));
    }

    #[test]
    fn scales_at_150pct_and_second_monitor() {
        let second = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
        let p = Placement { size: (340, 420), align: (-1, 1), offset: (16, -16) };
        let r = compute(second, 144, p);
        assert_eq!((r.left, r.bottom, r.right - r.left, r.bottom - r.top), (-1920 + 24, 1040 - 24, 510, 630));
    }
}
