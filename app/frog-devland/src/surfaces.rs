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

/// Altura mínima da ilha (DIPs).
const MIN_HEIGHT: u32 = 120;

/// Altura da janela para um conteúdo de `content` DIPs (+ margem), no mínimo 120 (o teto é a altura das
/// células, aplicado ao posicionar). Pura. +1 DIP de folga: o arredondamento DIP→px (ex.: 125%) não pode
/// deixar a janela menor que o conteúdo (apareceria a barra de rolagem sem motivo).
pub fn fit_height(content: f32) -> u32 {
    let h = (content + 2.0 * frog_devland_ui::WIN_PAD + 1.0).ceil().max(0.0) as u32;
    h.max(MIN_HEIGHT)
}

/// Reposiciona a ilha nas suas células com a altura `height` (Dev: pelo conteúdo; topo fixo).
pub fn resize_task(id: window::Id, s: &Island, height: Option<u32>, device: Option<String>, t: &Theme) -> Task<Result<(), String>> {
    let (g, c) = (grid(t), cr(s.cells()));
    window::run(id, move |w| monitors::place_cells(hwnd(w)?, g, c, height, device.as_deref()).map_err(|e| format!("tamanho: {e}")))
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
pub fn style_task(id: window::Id, s: &Island, height: Option<u32>, device: Option<String>, t: &Theme, look: &frog_devland_ui::Look, l: style::Layer) -> Task<Result<(isize, Option<String>), String>> {
    let (g, cells) = (grid(t), s.cells());
    let (b, dark) = (backdrop(look.backdrop), look.dark);
    window::run(id, move |w| {
        let h = hwnd(w)?;
        style::make_surface(h).map_err(|e| format!("estilo: {e}"))?;
        style::keep_backdrop_active(h, l).map_err(|e| format!("camada: {e}"))?;
        monitors::place_cells(h, g, cr(cells), height, device.as_deref()).map_err(|e| format!("posição: {e}"))?;
        style::set_resize_edges(h, edges(cells));
        let r = dwm::apply(h, b, dwm::Corners::Round, dark);
        style::show(h);
        Ok((h.raw(), (!r.errors.is_empty()).then(|| format!("dwm: {:?}", r.errors))))
    })
}

/// Células mais próximas da posição atual da janela (fim de um arrasto de borda).
pub fn snap_task(id: window::Id, t: &Theme, device: Option<String>) -> Task<Option<Cells>> {
    let g = grid(t);
    window::run(id, move |w| hwnd(w).ok().and_then(|h| monitors::snap_window(h, g, device.as_deref())).map(|(x, y, w, h)| Cells { x, y, w, h }))
}

/// Janela do modo layout: cobre a área de trabalho do monitor, por cima de tudo, semitransparente e com
/// teclado (Enter/Esc). Devolve o HWND.
pub fn overlay_task(id: window::Id, device: Option<String>, look: &frog_devland_ui::Look) -> Task<Result<isize, String>> {
    let dark = look.dark;
    window::run(id, move |w| {
        let h = hwnd(w)?;
        style::make_surface(h).map_err(|e| format!("estilo: {e}"))?;
        style::keep_backdrop_active(h, style::Layer::Front).map_err(|e| format!("camada: {e}"))?;
        let all = Grid { cols: 1, rows: 1, gap: 0 };
        monitors::place_cells(h, all, (0, 0, 1, 1), None, device.as_deref()).map_err(|e| format!("posição: {e}"))?;
        style::set_alpha(h, 236);
        let _ = dwm::apply(h, dwm::Backdrop::None, dwm::Corners::Square, dark);
        style::show(h);
        style::set_keyboard(&[h], true);
        Ok(h.raw())
    })
}

/// Janela-guia do arrasto de borda: cobre a área de trabalho, por cima de tudo, com o fundo na cor-chave
/// (transparente) e sem receber cliques nem teclado.
pub fn guide_task(id: window::Id, device: Option<String>, dark: bool) -> Task<Result<isize, String>> {
    window::run(id, move |w| {
        let h = hwnd(w)?;
        style::make_surface(h).map_err(|e| format!("estilo: {e}"))?;
        style::keep_backdrop_active(h, style::Layer::Front).map_err(|e| format!("camada: {e}"))?;
        let all = Grid { cols: 1, rows: 1, gap: 0 };
        monitors::place_cells(h, all, (0, 0, 1, 1), None, device.as_deref()).map_err(|e| format!("posição: {e}"))?;
        style::set_color_key(h, crate::layout::GUIDE_KEY);
        let _ = dwm::apply(h, dwm::Backdrop::None, dwm::Corners::Square, dark);
        style::show(h);
        Ok(h.raw())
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
    fn height_follows_content() {
        assert_eq!(fit_height(300.0), 317, "conteúdo + 2×8 + 1 de folga");
        assert_eq!(fit_height(10.0), 120, "mínimo");
    }

    #[test]
    fn inner_edges_only() {
        assert_eq!(edges(Cells { x: 9, y: 0, w: 3, h: 8 }), style::EDGE_LEFT);
        assert_eq!(edges(Cells { x: 0, y: 0, w: 9, h: 8 }), style::EDGE_RIGHT);
        assert_eq!(edges(Cells { x: 2, y: 2, w: 2, h: 2 }), 15);
    }
}
