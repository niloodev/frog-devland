//! Composição DWM: backdrop (Mica/Acrylic), cantos, modo escuro e sem borda do sistema.
use crate::SurfaceHwnd;
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMSBT_MAINWINDOW, DWMSBT_NONE,
    DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
    DWMWCP_ROUNDSMALL, DWMWINDOWATTRIBUTE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::UI::Controls::MARGINS;

/// Backdrop do sistema (Win11 22H2+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Backdrop {
    /// `DWMSBT_NONE`
    None,
    /// `DWMSBT_MAINWINDOW` — cor sólida tingida pelo wallpaper (quase preta no dark; chapada se inativa).
    Mica,
    /// `DWMSBT_TRANSIENTWINDOW` — vidro com blur ao vivo.
    #[default]
    Acrylic,
    /// `DWMSBT_TABBEDWINDOW`
    Tabbed,
}

/// Cantos (Win11). Raio fixo do DWM: `Round` ≈ 8 px, `RoundSmall` ≈ 4 px.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corners {
    /// `DWMWCP_DONOTROUND`
    Square,
    /// `DWMWCP_ROUND`
    #[default]
    Round,
    /// `DWMWCP_ROUNDSMALL`
    RoundSmall,
}

mod sealed {
    /// Tipos POD aceitos por `DwmSetWindowAttribute`.
    pub trait Attr: Copy {}
    impl Attr for i32 {}
    impl Attr for u32 {}
    impl Attr for super::DWM_WINDOW_CORNER_PREFERENCE {}
    impl Attr for super::DWM_SYSTEMBACKDROP_TYPE {}
}

fn set<T: sealed::Attr>(h: SurfaceHwnd, attr: DWMWINDOWATTRIBUTE, v: T) -> windows::core::Result<()> {
    // SAFETY: `v` é POD (selado) vivo durante a chamada; tamanho = size_of::<T>().
    unsafe { DwmSetWindowAttribute(h.hwnd(), attr, (&raw const v).cast(), size_of::<T>() as u32) }
}

/// Resultado por atributo; cada um é aplicado de forma independente.
#[derive(Debug, Default)]
pub struct ApplyReport {
    /// Erros como (atributo, erro); vazio = tudo aplicado.
    pub errors: Vec<(&'static str, windows::core::Error)>,
}

/// Estende o frame ao cliente e aplica dark mode, cantos e material (independentes); a borda de 1 px é a do Win11.
pub fn apply(h: SurfaceHwnd, backdrop: Backdrop, corners: Corners, dark: bool) -> ApplyReport {
    let mut r = ApplyReport::default();
    let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    // SAFETY: ponteiro para `MARGINS` local válido durante a chamada.
    if let Err(e) = unsafe { DwmExtendFrameIntoClientArea(h.hwnd(), &m) } {
        r.errors.push(("extend_frame", e));
    }
    let c = match corners {
        Corners::Square => DWMWCP_DONOTROUND,
        Corners::Round => DWMWCP_ROUND,
        Corners::RoundSmall => DWMWCP_ROUNDSMALL,
    };
    let b = match backdrop {
        Backdrop::None => DWMSBT_NONE,
        Backdrop::Mica => DWMSBT_MAINWINDOW,
        Backdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
        Backdrop::Tabbed => DWMSBT_TABBEDWINDOW,
    };
    for (name, res) in [
        ("dark_mode", set(h, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark))),
        ("corners", set(h, DWMWA_WINDOW_CORNER_PREFERENCE, c)),
        ("backdrop", set(h, DWMWA_SYSTEMBACKDROP_TYPE, b)),
    ] {
        if let Err(e) = res {
            r.errors.push((name, e));
        }
    }
    r
}
