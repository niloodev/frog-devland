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

/// Retângulo em px das células `c` dentro de `work`. Puro.
pub fn cell_rect(work: RECT, dpi: u32, g: Grid, c: CellRect) -> RECT {
    let gap = f64::from(scale(i32::try_from(g.gap).unwrap_or(0), dpi));
    let (aw, ah) = (f64::from(work.right - work.left), f64::from(work.bottom - work.top));
    let (cols, rows) = (f64::from(g.cols.max(1)), f64::from(g.rows.max(1)));
    let cw = ((aw - gap * (cols + 1.0)) / cols).max(1.0);
    let ch = ((ah - gap * (rows + 1.0)) / rows).max(1.0);
    let x = f64::from(work.left) + gap + f64::from(c.0) * (cw + gap);
    let y = f64::from(work.top) + gap + f64::from(c.1) * (ch + gap);
    let w = f64::from(c.2.max(1)) * cw + f64::from(c.2.max(1) - 1) * gap;
    let h = f64::from(c.3.max(1)) * ch + f64::from(c.3.max(1) - 1) * gap;
    let (l, t) = (x.round() as i32, y.round() as i32);
    RECT { left: l, top: t, right: (x + w).round() as i32, bottom: (y + h).round() as i32 }
}

/// Células mais próximas do retângulo `r` (px) em `work` (cantos arredondados para a linha da grade). Puro.
/// Inverso de [`cell_rect`] (conta o espaço entre células): encaixar o já encaixado não muda nada.
pub fn snap_rect(work: RECT, dpi: u32, g: Grid, r: RECT) -> CellRect {
    let gap = f64::from(scale(i32::try_from(g.gap).unwrap_or(0), dpi));
    let (cols, rows) = (f64::from(g.cols.max(1)), f64::from(g.rows.max(1)));
    let (sx, sy) = (((f64::from(work.right - work.left) - gap) / cols).max(1.0), ((f64::from(work.bottom - work.top) - gap) / rows).max(1.0));
    let line = |v: i32, origin: i32, off: f64, step: f64, max: f64| ((f64::from(v - origin) - off) / step).round().clamp(0.0, max);
    let x0 = line(r.left, work.left, gap, sx, cols - 1.0);
    let y0 = line(r.top, work.top, gap, sy, rows - 1.0);
    let x1 = line(r.right, work.left, 0.0, sx, cols).max(x0 + 1.0);
    let y1 = line(r.bottom, work.top, 0.0, sy, rows).max(y0 + 1.0);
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

/// Põe `h` nas células `c` do monitor `device` (`None` = principal), sem ativar.
pub fn place_cells(h: SurfaceHwnd, g: Grid, c: CellRect, device: Option<&str>) -> windows::core::Result<()> {
    let m = target(device).ok_or_else(windows::core::Error::from_thread)?;
    let t = cell_rect(m.work, m.dpi, g, c);
    // SAFETY: HWND validado (vivo, nosso); só posição/tamanho.
    unsafe {
        SetWindowPos(h.hwnd(), None, t.left, t.top, t.right - t.left, t.bottom - t.top, SWP_NOZORDER | SWP_NOACTIVATE)
    }
}

/// [`snap_rect`] com retângulos em tupla `(esq., topo, dir., base)`. Puro.
pub fn snap_tuple(work: (i32, i32, i32, i32), dpi: u32, g: Grid, r: (i32, i32, i32, i32)) -> CellRect {
    let rect = |t: (i32, i32, i32, i32)| RECT { left: t.0, top: t.1, right: t.2, bottom: t.3 };
    snap_rect(rect(work), dpi, g, rect(r))
}

/// Área de trabalho (px) e DPI do monitor `device`, para encaixar sem enumerar monitores a cada passo.
pub fn work_dpi(device: Option<&str>) -> Option<((i32, i32, i32, i32), u32)> {
    target(device).map(|m| ((m.work.left, m.work.top, m.work.right, m.work.bottom), m.dpi))
}

/// [`cell_rect`] com retângulos em tupla `(esq., topo, dir., base)`. Puro.
pub fn cell_tuple(work: (i32, i32, i32, i32), dpi: u32, g: Grid, c: CellRect) -> (i32, i32, i32, i32) {
    let r = cell_rect(RECT { left: work.0, top: work.1, right: work.2, bottom: work.3 }, dpi, g, c);
    (r.left, r.top, r.right, r.bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT { left: 0, top: 0, right: 2560, bottom: 1392 };

    #[test]
    fn cells_fill_work_area() {
        let g = Grid { cols: 12, rows: 8, gap: 16 };
        let r = cell_rect(WORK, 96, g, (9, 0, 3, 8));
        assert_eq!((r.right, r.top, r.bottom), (2560 - 16, 16, 1392 - 16));
        assert_eq!(snap_rect(WORK, 96, g, r), (9, 0, 3, 8));
        // Ida e volta em qualquer espaço e DPI.
        for (gap, dpi) in [(0, 96), (16, 96), (16, 144), (100, 96)] {
            let g = Grid { gap, ..g };
            for c in [(0, 0, 1, 1), (4, 0, 8, 3), (5, 3, 2, 4), (11, 7, 1, 1)] {
                assert_eq!(snap_rect(WORK, dpi, g, cell_rect(WORK, dpi, g, c)), c, "espaço {gap}, {dpi} dpi");
            }
        }
    }

}
