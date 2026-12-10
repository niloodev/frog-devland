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

fn scale(v: i32, dpi: u32) -> i32 {
    // Arredonda como o iced/winit.
    (i64::from(v) * i64::from(dpi) + 48).div_euclid(96).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Grade da área de trabalho: `cols × rows` células com `gap` DIPs na borda e entre células.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// Colunas.
    pub cols: u8,
    /// Linhas.
    pub rows: u8,
    /// Espaço (DIPs).
    pub gap: u32,
}

/// Células `(x, y, w, h)` da grade.
pub type CellRect = (u8, u8, u8, u8);

/// Retângulo em px das células `c` dentro de `work`. `height` (DIPs) encolhe a altura (topo fixo). Puro.
pub fn cell_rect(work: RECT, dpi: u32, g: Grid, c: CellRect, height: Option<u32>) -> RECT {
    let gap = f64::from(scale(i32::try_from(g.gap).unwrap_or(0), dpi));
    let (aw, ah) = (f64::from(work.right - work.left), f64::from(work.bottom - work.top));
    let (cols, rows) = (f64::from(g.cols.max(1)), f64::from(g.rows.max(1)));
    let cw = ((aw - gap * (cols + 1.0)) / cols).max(1.0);
    let ch = ((ah - gap * (rows + 1.0)) / rows).max(1.0);
    let x = f64::from(work.left) + gap + f64::from(c.0) * (cw + gap);
    let y = f64::from(work.top) + gap + f64::from(c.1) * (ch + gap);
    let w = f64::from(c.2.max(1)) * cw + f64::from(c.2.max(1) - 1) * gap;
    let mut h = f64::from(c.3.max(1)) * ch + f64::from(c.3.max(1) - 1) * gap;
    if let Some(px) = height {
        h = h.min(f64::from(scale(i32::try_from(px).unwrap_or(i32::MAX), dpi)));
    }
    let (l, t) = (x.round() as i32, y.round() as i32);
    RECT { left: l, top: t, right: (x + w).round() as i32, bottom: (y + h).round() as i32 }
}

/// Células mais próximas do retângulo `r` (px) em `work` (cantos arredondados para a linha da grade). Puro.
pub fn snap_rect(work: RECT, g: Grid, r: RECT) -> CellRect {
    let (aw, ah) = (f64::from((work.right - work.left).max(1)), f64::from((work.bottom - work.top).max(1)));
    let (cols, rows) = (f64::from(g.cols.max(1)), f64::from(g.rows.max(1)));
    let fx = |v: i32| (f64::from(v - work.left) / aw * cols).round().clamp(0.0, cols);
    let fy = |v: i32| (f64::from(v - work.top) / ah * rows).round().clamp(0.0, rows);
    let x0 = fx(r.left).min(cols - 1.0);
    let y0 = fy(r.top).min(rows - 1.0);
    let x1 = fx(r.right).max(x0 + 1.0);
    let y1 = fy(r.bottom).max(y0 + 1.0);
    (x0 as u8, y0 as u8, (x1 - x0) as u8, (y1 - y0) as u8)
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

/// Põe `h` nas células `c` do monitor `device` (`None` = principal), sem ativar; `height` (DIPs) encolhe.
pub fn place_cells(h: SurfaceHwnd, g: Grid, c: CellRect, height: Option<u32>, device: Option<&str>) -> windows::core::Result<()> {
    let m = target(device).ok_or_else(windows::core::Error::from_thread)?;
    let t = cell_rect(m.work, m.dpi, g, c, height);
    // SAFETY: HWND validado (vivo, nosso); só posição/tamanho.
    unsafe {
        SetWindowPos(h.hwnd(), None, t.left, t.top, t.right - t.left, t.bottom - t.top, SWP_NOZORDER | SWP_NOACTIVATE)
    }
}

/// Área de trabalho (px de tela, `(esq., topo, dir., base)`) do monitor `device`.
pub fn work_area(device: Option<&str>) -> Option<(i32, i32, i32, i32)> {
    target(device).map(|m| (m.work.left, m.work.top, m.work.right, m.work.bottom))
}

/// [`snap_rect`] com retângulos em tupla `(esq., topo, dir., base)` (prévia durante o arrasto). Puro.
pub fn snap_tuple(work: (i32, i32, i32, i32), g: Grid, r: (i32, i32, i32, i32)) -> CellRect {
    let rect = |t: (i32, i32, i32, i32)| RECT { left: t.0, top: t.1, right: t.2, bottom: t.3 };
    snap_rect(rect(work), g, rect(r))
}

/// Células mais próximas da posição atual de `h` no monitor `device` (depois de o usuário puxar a borda).
pub fn snap_window(h: SurfaceHwnd, g: Grid, device: Option<&str>) -> Option<CellRect> {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let m = target(device)?;
    let mut r = RECT::default();
    // SAFETY: HWND validado; `r` local.
    unsafe { GetWindowRect(h.hwnd(), &mut r) }.ok()?;
    Some(snap_rect(m.work, g, r))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT { left: 0, top: 0, right: 2560, bottom: 1392 };

    #[test]
    fn cells_fill_work_area() {
        let g = Grid { cols: 12, rows: 8, gap: 16 };
        let r = cell_rect(WORK, 96, g, (9, 0, 3, 8), None);
        assert_eq!((r.right, r.top, r.bottom), (2560 - 16, 16, 1392 - 16));
        assert_eq!(snap_rect(WORK, g, r), (9, 0, 3, 8));
        let short = cell_rect(WORK, 96, g, (9, 0, 3, 8), Some(300));
        assert_eq!(short.bottom - short.top, 300);
    }

}
