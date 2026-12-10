//! Estilos das ilhas: fora do Alt+Tab, sem roubar foco, no fundo da ordem Z (desktop).
use crate::SurfaceHwnd;
use windows::Win32::Foundation::{GetLastError, SetLastError, WIN32_ERROR};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WINDOW_LONG_PTR_INDEX,
    WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_SYSMENU,
};

/// Ajusta um `GWL_*` (32 bits úteis): `(v & !clear) | set`. Erro real via `GetLastError`.
///
/// # Safety
/// `h` deve ser um HWND validado do próprio processo.
unsafe fn patch_long(
    h: windows::Win32::Foundation::HWND,
    idx: WINDOW_LONG_PTR_INDEX,
    clear: u32,
    set: u32,
) -> windows::core::Result<()> {
    // SAFETY: contrato da função (HWND nosso e vivo); só lê/escreve o estilo.
    unsafe {
        // Estilos ocupam 32 bits; truncar o isize é intencional.
        let v = GetWindowLongPtrW(h, idx) as u32;
        SetLastError(WIN32_ERROR(0));
        if SetWindowLongPtrW(h, idx, ((v & !clear) | set) as isize) == 0 && GetLastError().0 != 0 {
            return Err(windows::core::Error::from_thread());
        }
    }
    Ok(())
}

/// `+TOOLWINDOW +NOACTIVATE −APPWINDOW`; remove legenda/menu (o DWM desenharia o botão ✕
/// no frame estendido). Topmost vem de `Level::AlwaysOnTop` na criação; `Layer::Desktop` tira em `keep_backdrop_active`.
pub fn make_surface(h: SurfaceHwnd) -> windows::core::Result<()> {
    let h = h.hwnd();
    // SAFETY: HWND validado (vivo, nosso processo); as chamadas só leem/escrevem estilos.
    unsafe {
        patch_long(h, GWL_STYLE, (WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0, 0)?;
        patch_long(h, GWL_EXSTYLE, WS_EX_APPWINDOW.0, (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0)?;
        SetWindowPos(
            h,
            None,
            0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
    }
}

const SUBCLASS_ID: usize = 0xFE_0001;

static ERASE_BLACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Liga o `WM_ERASEBKGND` preto (GPU: transparente sob o frame estendido); desligado (CPU) não apaga, evita piscar.
pub fn set_erase_black(on: bool) {
    ERASE_BLACK.store(on, std::sync::atomic::Ordering::Relaxed);
}

unsafe extern "system" fn always_active(
    h: windows::Win32::Foundation::HWND,
    msg: u32,
    wp: windows::Win32::Foundation::WPARAM,
    lp: windows::Win32::Foundation::LPARAM,
    _id: usize,
    data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::WPARAM;
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows::Win32::Foundation::{LPARAM, LRESULT, RECT};
    use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, FillRect, GetStockObject, HBRUSH, HDC};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, HWND_BOTTOM, SWP_NOZORDER, WINDOWPOS, WM_ERASEBKGND, WM_NCACTIVATE, WM_NCDESTROY,
        WM_NCPAINT, WM_WINDOWPOSCHANGING,
    };
    // SAFETY: repasse ao próximo proc da cadeia com argumentos recebidos do sistema; o HDC de
    // WM_ERASEBKGND, o WINDOWPOS de WM_WINDOWPOSCHANGING e o RECT de WM_SIZING são válidos durante a mensagem. As propriedades
    // da janela (`GetPropW`/`RemovePropW`) só guardam inteiro/marcador, nunca desreferenciados; saem em
    // WM_NCDESTROY.
    unsafe {
        match msg {
            // Camada desktop (`data` = PIN_BOTTOM): qualquer mudança de ordem Z volta para o fundo.
            // lParam de WM_WINDOWPOSCHANGING aponta para um WINDOWPOS válido, alinhado e exclusivo
            // durante a mensagem; checado contra nulo mesmo assim.
            WM_WINDOWPOSCHANGING if data == PIN_BOTTOM => {
                if let Some(pos) = (lp.0 as *mut WINDOWPOS).as_mut()
                    && pos.flags.0 & SWP_NOZORDER.0 == 0
                {
                    pos.hwndInsertAfter = HWND_BOTTOM;
                }
                DefSubclassProc(h, msg, wp, lp)
            }
            // DWM só desenha backdrop em janela "ativa": sempre responde ativo. `lParam = -1` impede o
            // DefWindowProc de pintar a moldura clássica na superfície (aparecia nos cantos).
            WM_NCACTIVATE => DefSubclassProc(h, msg, WPARAM(1), LPARAM(-1)),
            // Sem área não-cliente visível: nada a pintar.
            WM_NCPAINT => LRESULT(0),
            // GPU: preto = transparente com o frame estendido; limpa restos de GDI sob o wgpu. CPU: não
            // apaga (o quadro inteiro vem do tiny-skia; o preto piscava a cada passo do redimensionar).
            WM_ERASEBKGND if !ERASE_BLACK.load(std::sync::atomic::Ordering::Relaxed) => LRESULT(1),
            WM_ERASEBKGND => {
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                FillRect(HDC(wp.0 as *mut _), &r, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                LRESULT(1)
            }
            // Bordas liberadas por `set_resize_edges` (6 px; cantos onde duas se encontram) redimensionam.
            windows::Win32::UI::WindowsAndMessaging::WM_NCHITTEST => {
                use windows::Win32::UI::WindowsAndMessaging::{
                    GetPropW, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
                };
                let (x, y) = (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16));
                let mut r = RECT::default();
                if GetWindowRect(h, &mut r).is_err() {
                    return DefSubclassProc(h, msg, wp, lp);
                }
                let near = (x < r.left + RESIZE_EDGE, x >= r.right - RESIZE_EDGE, y < r.top + RESIZE_EDGE, y >= r.bottom - RESIZE_EDGE);
                // A propriedade só é lida perto de uma borda (o hit-test chega a cada movimento do mouse).
                if !(near.0 || near.1 || near.2 || near.3) {
                    return DefSubclassProc(h, msg, wp, lp);
                }
                let mask = GetPropW(h, RESIZE_EDGES_PROP).0 as usize;
                let on = (near.0 && mask & EDGE_LEFT != 0, near.1 && mask & EDGE_RIGHT != 0, near.2 && mask & EDGE_TOP != 0, near.3 && mask & EDGE_BOTTOM != 0);
                let hit = match on {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, ..) => HTLEFT,
                    (_, true, ..) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (.., true) => HTBOTTOM,
                    _ => return DefSubclassProc(h, msg, wp, lp),
                };
                LRESULT(hit as isize)
            }
            // Arrasto de borda: começo (o app mostra a guia), andamento (prévia) e fim (encaixa na grade).
            windows::Win32::UI::WindowsAndMessaging::WM_ENTERSIZEMOVE => {
                if let Some(f) = SIZE_SINK.get() {
                    f(SizeEvent::Start(h.0 as isize));
                }
                DefSubclassProc(h, msg, wp, lp)
            }
            // lParam de WM_SIZING aponta para o RECT (tela) proposto, válido durante a mensagem; só lido.
            windows::Win32::UI::WindowsAndMessaging::WM_SIZING => {
                if let (Some(f), Some(r)) = (SIZE_SINK.get(), (lp.0 as *const RECT).as_ref()) {
                    f(SizeEvent::Sizing(h.0 as isize, (r.left, r.top, r.right, r.bottom)));
                }
                DefSubclassProc(h, msg, wp, lp)
            }
            windows::Win32::UI::WindowsAndMessaging::WM_EXITSIZEMOVE => {
                if let Some(f) = SIZE_SINK.get() {
                    f(SizeEvent::End(h.0 as isize));
                }
                DefSubclassProc(h, msg, wp, lp)
            }
            WM_NCDESTROY => {
                use windows::Win32::UI::WindowsAndMessaging::RemovePropW;
                let _ = RemovePropW(h, RESIZE_EDGES_PROP);
                let _ = RemoveWindowSubclass(h, Some(always_active), SUBCLASS_ID);
                DefSubclassProc(h, msg, wp, lp)
            }
            _ => DefSubclassProc(h, msg, wp, lp),
        }
    }
}

/// `data` da subclass: manter a janela no fundo da ordem Z.
const PIN_BOTTOM: usize = 1;
/// Faixa da borda que redimensiona (px).
const RESIZE_EDGE: i32 = 6;
/// Propriedade da janela: bordas que redimensionam (máscara `EDGE_*`, sem ponteiro).
const RESIZE_EDGES_PROP: windows::core::PCWSTR = windows::core::w!("devland.edges");
/// Borda esquerda.
pub const EDGE_LEFT: usize = 1;
/// Borda direita.
pub const EDGE_RIGHT: usize = 2;
/// Borda de cima.
pub const EDGE_TOP: usize = 4;
/// Borda de baixo.
pub const EDGE_BOTTOM: usize = 8;

/// Arrasto de uma borda de ilha (`HWND` bruto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeEvent {
    /// Começou (`WM_ENTERSIZEMOVE`).
    Start(isize),
    /// Retângulo proposto em px de tela `(esq., topo, dir., base)` (`WM_SIZING`, a cada movimento).
    Sizing(isize, (i32, i32, i32, i32)),
    /// Terminou (`WM_EXITSIZEMOVE`).
    End(isize),
}

type SizeSink = Box<dyn Fn(SizeEvent) + Send + Sync>;
static SIZE_SINK: std::sync::OnceLock<SizeSink> = std::sync::OnceLock::new();

/// Quem ouve os arrastos de borda, chamado na thread da janela. Só o 1º vale.
pub fn on_size_event(f: impl Fn(SizeEvent) + Send + Sync + 'static) {
    let _ = SIZE_SINK.set(Box::new(f));
}

/// Bordas que redimensionam (máscara `EDGE_*`; 0 = nenhuma).
pub fn set_resize_edges(h: SurfaceHwnd, mask: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{RemovePropW, SetPropW};
    // SAFETY: HWND validado (vivo, nosso); a propriedade guarda só um inteiro (nunca desreferenciado) e é
    // removida em WM_NCDESTROY.
    unsafe {
        if mask == 0 {
            let _ = RemovePropW(h.hwnd(), RESIZE_EDGES_PROP);
        } else {
            let _ = SetPropW(h.hwnd(), RESIZE_EDGES_PROP, Some(windows::Win32::Foundation::HANDLE(mask as *mut _)));
        }
    }
}

/// Janela semitransparente por inteiro (`WS_EX_LAYERED` + alfa constante; vale também na CPU).
pub fn set_alpha(h: SurfaceHwnd, alpha: u8) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::WindowsAndMessaging::{LWA_ALPHA, SetLayeredWindowAttributes, WS_EX_LAYERED};
    // SAFETY: HWND validado (vivo, nosso); só o estilo estendido e o alfa da própria janela.
    unsafe {
        let _ = patch_long(h.hwnd(), GWL_EXSTYLE, 0, WS_EX_LAYERED.0);
        let _ = SetLayeredWindowAttributes(h.hwnd(), COLORREF(0), alpha, LWA_ALPHA);
    }
}

/// Janela-guia: a cor `rgb` vira transparente (`LWA_COLORKEY`, vale também na CPU) e os cliques
/// atravessam (`WS_EX_TRANSPARENT`).
pub fn set_color_key(h: SurfaceHwnd, rgb: (u8, u8, u8)) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::WindowsAndMessaging::{LWA_COLORKEY, SetLayeredWindowAttributes, WS_EX_LAYERED, WS_EX_TRANSPARENT};
    let key = COLORREF(u32::from(rgb.0) | (u32::from(rgb.1) << 8) | (u32::from(rgb.2) << 16));
    // SAFETY: HWND validado (vivo, nosso); só o estilo estendido e a cor-chave da própria janela.
    unsafe {
        let _ = patch_long(h.hwnd(), GWL_EXSTYLE, 0, (WS_EX_LAYERED | WS_EX_TRANSPARENT).0);
        let _ = SetLayeredWindowAttributes(h.hwnd(), key, 0, LWA_COLORKEY);
    }
}

/// Camada de uma ilha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Fundo da ordem Z, atrás de todas as janelas (ilhas "no desktop").
    Desktop,
    /// Ilha do desktop durante "mostrar área de trabalho" (Win+D): acima do desktop, sem topmost.
    Raised,
    /// Chamada pelo atalho global: por cima de tudo (topmost) até o foco mudar.
    Front,
}

/// Mantém o backdrop (Acrylic/Mica) visível com a surface inativa e aplica a camada. Chamar na
/// thread da janela (pode ser chamada de novo: atualiza a camada).
pub fn keep_backdrop_active(h: SurfaceHwnd, layer: Layer) -> windows::core::Result<()> {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Shell::SetWindowSubclass;
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_NCACTIVATE};
    let h = h.hwnd();
    // SAFETY: HWND validado (vivo, nosso) e chamado na thread dona da janela (exigência do
    // SetWindowSubclass); proc estático sem estado, removido em WM_NCDESTROY; SendMessage/Redraw
    // só sobre a própria janela.
    unsafe {
        let data = if layer == Layer::Desktop { PIN_BOTTOM } else { 0 };
        if !SetWindowSubclass(h, Some(always_active), SUBCLASS_ID, data).as_bool() {
            return Err(windows::core::Error::from_thread());
        }
        use windows::Win32::UI::WindowsAndMessaging::{HWND_BOTTOM, HWND_NOTOPMOST, SWP_NOMOVE, SWP_NOSIZE};
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        match layer {
            Layer::Desktop => {
                // Sai do topmost (o winit cria com AlwaysOnTop) e vai para o fundo.
                let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
            }
            Layer::Raised => {
                use windows::Win32::UI::WindowsAndMessaging::HWND_TOP;
                let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, flags);
            }
            Layer::Front => {
                use windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST;
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            }
        }
        SendMessageW(h, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(-1)));
        // Repinta já (apaga moldura antiga deixada pelo winit/GDI).
        use windows::Win32::Graphics::Gdi::{RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow};
        let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME);
    }
    Ok(())
}

/// Oculta. Volta com [`show`].
pub fn hide(h: SurfaceHwnd) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    // SAFETY: HWND validado (vivo, nosso); só muda a visibilidade.
    let _ = unsafe { ShowWindow(h.hwnd(), SW_HIDE) };
}

/// Mostra sem ativar. Use em vez do `set_visible`/`set_mode` do winit, que regrava o estilo
/// e traz de volta a barra de título.
pub fn show(h: SurfaceHwnd) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
    // SAFETY: HWND validado (vivo, nosso); só muda a visibilidade.
    let _ = unsafe { ShowWindow(h.hwnd(), SW_SHOWNOACTIVATE) };
}

/// Liga/desliga o teclado nas ilhas (caixa de pesquisa). Ligado: tira `NOACTIVATE` e ativa a ilha sob o
/// cursor (a que recebeu o clique; senão a 1ª). Desligado: volta `NOACTIVATE` (o foco fica onde estiver
/// até o próximo clique fora). `false` = o Windows negou o foco: o estilo já voltou ao normal.
pub fn set_keyboard(islands: &[SurfaceHwnd], on: bool) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetCursorPos, SetForegroundWindow, WindowFromPoint};
    for h in islands {
        set_noactivate(*h, !on);
    }
    if !on || islands.is_empty() {
        return !on;
    }
    // SAFETY: consultas puras; `pt` local; `SetForegroundWindow` só numa ilha nossa validada (pode ser
    // negado pelo bloqueio de primeiro plano: tratado abaixo).
    let ok = unsafe {
        let mut pt = POINT::default();
        let under = if GetCursorPos(&mut pt).is_ok() { GetAncestor(WindowFromPoint(pt), GA_ROOT) } else { Default::default() };
        let target = islands.iter().find(|h| h.hwnd() == under).unwrap_or(&islands[0]);
        SetForegroundWindow(target.hwnd()).as_bool()
    };
    if !ok {
        // Sem foco não chegam teclas nem "perdeu o foco": não deixa o modo teclado preso.
        for h in islands {
            set_noactivate(*h, true);
        }
    }
    ok
}

/// Põe/tira `WS_EX_NOACTIVATE` (sem mexer no foco). O restyle (`make_surface`) sempre põe.
pub fn set_noactivate(h: SurfaceHwnd, on: bool) {
    let (clear, set) = if on { (0, WS_EX_NOACTIVATE.0) } else { (WS_EX_NOACTIVATE.0, 0) };
    // SAFETY: HWND validado (vivo, nosso); só o estilo estendido.
    let _ = unsafe { patch_long(h.hwnd(), GWL_EXSTYLE, clear, set) };
}
