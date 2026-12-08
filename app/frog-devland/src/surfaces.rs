//! Janelas das ilhas: abrem ocultas, são estilizadas/posicionadas e só então aparecem.
use frog_devland_config::{Backdrop, Island, Theme};
use frog_devland_win::monitors::{self, Placement};
use frog_devland_win::{SurfaceHwnd, dwm, style};
use iced::Task;
use iced::window::{self, raw_window_handle::RawWindowHandle};

/// Placement da ilha (margem `space.edge` para dentro nos eixos ancorados). `width` = largura puxada pela
/// borda (`None` = a da config); `height` = altura pelo conteúdo (até `size[1]`, o teto; `None` = o teto).
pub fn placement(s: &Island, t: &Theme, width: Option<u32>, height: Option<u32>) -> Placement {
    let e = i32::from(t.space.edge);
    let (ax, ay) = s.anchor.align();
    let offset = (-i32::from(ax) * e + s.offset[0], -i32::from(ay) * e + s.offset[1]);
    let h = height.map_or(s.size[1], |h| h.min(s.size[1]));
    Placement { size: (width.unwrap_or(s.size[0]), h), align: (ax, ay), offset }
}

/// Largura mínima ao puxar a borda (DIPs; ou a da config, se menor).
const MIN_WIDTH: u32 = 400;

/// Altura mínima da ilha (DIPs).
const MIN_HEIGHT: u32 = 120;

/// Altura da janela para um conteúdo de `content` DIPs (+ margem), entre o mínimo e o teto `max`. Pura.
/// +1 DIP de folga: o arredondamento DIP→px (ex.: 125%) não pode deixar a janela menor que o conteúdo
/// (apareceria a barra de rolagem sem motivo).
pub fn fit_height(content: f32, max: u32) -> u32 {
    let h = (content + 2.0 * frog_devland_ui::WIN_PAD + 1.0).ceil().max(0.0) as u32;
    h.clamp(MIN_HEIGHT.min(max), max)
}

/// Reposiciona/redimensiona a ilha para a altura `height` (âncora mantida: no topo, cresce para baixo).
pub fn resize_task(id: window::Id, s: &Island, width: Option<u32>, height: u32, device: Option<String>, t: &Theme) -> Task<Result<(), String>> {
    let p = placement(s, t, width, Some(height));
    window::run(id, move |w| monitors::place(hwnd(w)?, p, device.as_deref()).map_err(|e| format!("tamanho: {e}")))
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

/// Estilo Win32 + camada + posição no monitor `device` + DWM (material, cantos, escuro); mostra ao fim.
/// Devolve o HWND (para vigiar se a ilha está coberta) e o erro de DWM, se houver (a ilha aparece igual).
pub fn style_task(
    id: window::Id,
    s: &Island,
    (width, height): (Option<u32>, Option<u32>),
    device: Option<String>,
    t: &Theme,
    look: &frog_devland_ui::Look,
    l: style::Layer,
) -> Task<Result<(isize, Option<String>), String>> {
    let p = placement(s, t, width, height);
    let min_w = MIN_WIDTH.min(s.size[0]);
    let left_side = s.anchor.align().0 < 0;
    let (b, dark) = (backdrop(look.backdrop), look.dark);
    window::run(id, move |w| {
        let h = hwnd(w)?;
        style::make_surface(h).map_err(|e| format!("estilo: {e}"))?;
        style::keep_backdrop_active(h, l).map_err(|e| format!("camada: {e}"))?;
        monitors::place(h, p, device.as_deref()).map_err(|e| format!("posição: {e}"))?;
        // Puxar a borda de dentro alarga a ilha (direita se ancorada à esquerda); não fica mais estreita que isto.
        style::set_min_width(h, min_w);
        style::set_resize_right(h, left_side);
        let r = dwm::apply(h, b, dwm::Corners::Round, dark);
        style::show(h);
        Ok((h.raw(), (!r.errors.is_empty()).then(|| format!("dwm: {:?}", r.errors))))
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
    use super::fit_height;

    #[test]
    fn height_follows_content_within_limits() {
        assert_eq!(fit_height(300.0, 640), 317, "conteúdo + 2×8 + 1 de folga");
        assert_eq!(fit_height(900.0, 640), 640, "teto: rola");
        assert_eq!(fit_height(10.0, 640), 120, "mínimo");
        assert_eq!(fit_height(10.0, 90), 90, "teto menor que o mínimo");
    }
}
