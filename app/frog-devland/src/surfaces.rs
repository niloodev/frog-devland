//! Janelas das ilhas: abrem ocultas, são estilizadas/posicionadas nas células da grade e só então aparecem.
use frog_devland_config::grid::{COLS, Cells, ROWS};
use frog_devland_config::{Backdrop, Island, Theme};
use frog_devland_win::monitors::{self, CellRect, Grid};
use frog_devland_win::{SurfaceHwnd, dwm, style};
use iced::Task;
use iced::window::{self, raw_window_handle::RawWindowHandle};

/// Grade da área de trabalho (`space.edge` na borda e entre ilhas).
pub fn grid(t: &Theme) -> Grid {
    Grid { cols: COLS, rows: ROWS, gap: u32::from(t.space.edge) }
}

fn cr(c: Cells) -> CellRect {
    (c.x, c.y, c.w, c.h)
}

/// Bordas que redimensionam: as que não encostam na borda da grade.
pub fn edges(c: Cells) -> usize {
    let mut m = 0;
    if c.x > 0 {
        m |= style::EDGE_LEFT;
    }
    if c.x + c.w < COLS {
        m |= style::EDGE_RIGHT;
    }
    if c.y > 0 {
        m |= style::EDGE_TOP;
    }
    if c.y + c.h < ROWS {
        m |= style::EDGE_BOTTOM;
    }
    m
}

/// Material do DWM (já resolvido pelo `Look`: `System` vira Acrylic ou nenhum).
fn backdrop(b: Backdrop) -> dwm::Backdrop {
    match b {
        Backdrop::Mica => dwm::Backdrop::Mica,
        Backdrop::Acrylic => dwm::Backdrop::Acrylic,
        Backdrop::None | Backdrop::System => dwm::Backdrop::None,
    }
}

/// Settings de abertura: oculta até ser estilizada/posicionada (sem "flash").
pub fn window_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(64.0, 64.0),
        visible: false,
        decorations: false,
        transparent: true,
        resizable: false,
        platform_specific: window::settings::PlatformSpecific { skip_taskbar: true, drag_and_drop: false, ..Default::default() },
        ..Default::default()
    }
}

/// Camada Win32: fundo da ordem Z; acima do desktop durante Win+D.
pub fn layer(desktop_shown: bool) -> style::Layer {
    if desktop_shown { style::Layer::Raised } else { style::Layer::Desktop }
}

/// Estilo Win32 + camada + células no monitor `device` + bordas que redimensionam + DWM; mostra ao fim.
/// Devolve o HWND (para vigiar se a ilha está coberta) e o erro de DWM, se houver (a ilha aparece igual).
pub fn style_task(id: window::Id, s: &Island, device: Option<String>, t: &Theme, look: &frog_devland_ui::Look, l: style::Layer) -> Task<Result<(isize, Option<String>), String>> {
    let (g, cells) = (grid(t), s.cells());
    let (b, dark) = (backdrop(look.backdrop), look.dark);
    window::run(id, move |w| {
        let h = hwnd(w)?;
        style::make_surface(h).map_err(|e| format!("estilo: {e}"))?;
        style::keep_backdrop_active(h, l).map_err(|e| format!("camada: {e}"))?;
        monitors::place_cells(h, g, cr(cells), device.as_deref()).map_err(|e| format!("posição: {e}"))?;
        style::set_resize_edges(h, edges(cells));
        let r = dwm::apply(h, b, dwm::Corners::Round, dark);
        style::show(h);
        Ok((h.raw(), (!r.errors.is_empty()).then(|| format!("dwm: {:?}", r.errors))))
    })
}

/// Ícone do app numa janela normal (a de configuração: barra de título e barra de tarefas).
pub fn icon_task(id: window::Id) -> Task<()> {
    window::run(id, |w| {
        if let Ok(h) = hwnd(w) {
            style::set_app_icon(h);
        }
    })
}

/// Só a camada (Win+D, atalho).
pub fn layer_task(id: window::Id, l: style::Layer) -> Task<Result<(), String>> {
    window::run(id, move |w| style::keep_backdrop_active(hwnd(w)?, l).map_err(|e| format!("camada: {e}")))
}

fn hwnd(w: &dyn window::Window) -> Result<SurfaceHwnd, String> {
    let h = w.window_handle().map_err(|e| format!("handle: {e}"))?;
    match h.as_raw() {
        RawWindowHandle::Win32(h) => SurfaceHwnd::new(h.hwnd.get()).ok_or_else(|| "janela não é nossa/morta".into()),
        _ => Err("handle não-Win32".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_edges_only() {
        assert_eq!(edges(Cells { x: 9, y: 0, w: 3, h: 8 }), style::EDGE_LEFT);
        assert_eq!(edges(Cells { x: 0, y: 0, w: 9, h: 8 }), style::EDGE_RIGHT);
        assert_eq!(edges(Cells { x: 2, y: 2, w: 2, h: 2 }), 15);
    }
}
