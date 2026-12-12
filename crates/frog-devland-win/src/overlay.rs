//! Janela da grade: uma por monitor, nativa (sem iced), transparente por pixel (`UpdateLayeredWindow`), que
//! existe só durante um arrasto ou o modo layout. Recebe o mouse e o teclado no próprio wndproc e desenha
//! [`Scene`]s: responde na hora mesmo com o botão apertado, igual na CPU e na GPU.
//!
//! Uma sessão por vez, sempre na thread da UI.
use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, E_OUTOFMEMORY, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, GdiFlush, HBITMAP, HDC, HGDIOBJ,
    OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::MK_LBUTTON;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON, HOT_KEY_MODIFIERS, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_SWAPBUTTON, SPI_SETWORKAREA, WM_CLOSE, WM_SETTINGCHANGE, CreateWindowExW, DefWindowProcW, DestroyWindow, HCURSOR, IDC_ARROW, IDC_HAND, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW, RegisterClassW,
    SW_SHOWNOACTIVATE, SetCursor, SetForegroundWindow, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_CAPTURECHANGED, WM_DISPLAYCHANGE, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

/// Retângulo em px `(esq., topo, dir., base)`.
pub type Rect = (i32, i32, i32, i32);
/// Cor sRGB com alfa reto.
pub type Rgba = [u8; 4];

/// Retângulo de cantos redondos, em px da janela.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Onde.
    pub rect: Rect,
    /// Raio dos cantos.
    pub radius: i32,
    /// Preenchimento.
    pub fill: Rgba,
    /// Contorno (para dentro).
    pub border: Rgba,
    /// Espessura do contorno.
    pub width: i32,
}

/// Texto de uma linha, centrado em `rect`.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    /// Onde.
    pub rect: Rect,
    /// Texto.
    pub text: String,
    /// Altura da fonte (px).
    pub size: i32,
    /// Semibold.
    pub strong: bool,
    /// Cor.
    pub color: Rgba,
}

/// Ponteiro do mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    /// Seta.
    #[default]
    Arrow,
    /// Mão (botão).
    Hand,
    /// Mover.
    Move,
    /// Largura.
    Horizontal,
    /// Altura.
    Vertical,
    /// Canto ↘.
    DiagonalDown,
    /// Canto ↗.
    DiagonalUp,
}

/// Uma peça da cena.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Forma.
    Shape(Shape),
    /// Texto.
    Label(Label),
}

impl From<Shape> for Piece {
    fn from(s: Shape) -> Self {
        Self::Shape(s)
    }
}

impl From<Label> for Piece {
    fn from(l: Label) -> Self {
        Self::Label(l)
    }
}

/// O que desenhar: o véu e as peças, de baixo para cima.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// Véu sobre a área toda (alfa 0 deixaria o clique atravessar).
    pub veil: Rgba,
    /// Peças, de baixo para cima.
    pub pieces: Vec<Piece>,
    /// Ponteiro.
    pub cursor: Cursor,
}

/// Entrada de uma das janelas (px relativos a ela).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Mouse andou.
    Move(i32, i32),
    /// Botão esquerdo apertado.
    Press(i32, i32),
    /// Botão esquerdo solto.
    Release(i32, i32),
    /// Enter.
    Confirm,
    /// Esc ou botão direito.
    Cancel,
    /// Outra janela tomou o mouse no meio do arrasto, ou o botão foi solto fora da nossa vista.
    Lost,
}

/// Resposta a uma entrada.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Nada a redesenhar; só o ponteiro.
    Keep(Cursor),
    /// Redesenha estas janelas (índice, cena).
    Show(Vec<(usize, Scene)>),
    /// Acabou: fecha todas.
    Done,
}

/// Quem responde: `(índice da janela, entrada)`.
pub type Handler = Box<dyn FnMut(usize, Input) -> Reply>;

struct Win {
    h: HWND,
    at: Rect,
    dib: Option<Dib>,
    shown: bool,
    cursor: Cursor,
}

struct Session {
    wins: Vec<Win>,
    /// Fora (`None`) enquanto roda: uma entrada reentrante é ignorada.
    handler: Option<Handler>,
    /// Botão esquerdo apertado (arrasto possível).
    down: bool,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

const ESC_HOTKEY: i32 = 1;

/// Há uma sessão aberta (nesta thread).
pub fn active() -> bool {
    SESSION.with(|s| s.try_borrow().map_or(true, |s| s.is_some()))
}

/// Arrasto que já começou noutra janela nossa (botão apertado): cria a janela sobre `work`, que passa a receber
/// o mouse até soltar. Nasce toda transparente (o Windows não entrega o mouse a uma janela oculta) e só desenha
/// na 1ª [`Reply::Show`]. Esc cancela (atalho só enquanto durar).
pub fn start_drag(work: Rect, handler: Handler) -> windows::core::Result<()> {
    stop();
    let win = create(work, false)?;
    let h = win.h;
    SESSION.with(|s| *s.borrow_mut() = Some(Session { wins: vec![win], handler: Some(handler), down: true }));
    if !show(&[(0, Scene::default())]) {
        stop();
        return Err(E_OUTOFMEMORY.into());
    }
    // SAFETY: janela nossa, viva, desta thread. O atalho sai em `stop`. O resto só consulta.
    let held = unsafe {
        let _ = RegisterHotKey(Some(h), ESC_HOTKEY, HOT_KEY_MODIFIERS(0), u32::from(VK_ESCAPE.0));
        SetCapture(h);
        // O botão pode já ter sido solto noutro app enquanto o aperto esperava na fila: o aviso foi para lá.
        let key = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(i32::from(key.0)) < 0
    };
    if !held {
        stop();
    }
    Ok(())
}

/// Editor aberto sobre estes monitores (`(área, cena inicial)`), com teclado na 1ª janela.
pub fn start_editor(works: Vec<(Rect, Scene)>, handler: Handler) -> windows::core::Result<()> {
    stop();
    let mut wins = Vec::new();
    let mut scenes = Vec::new();
    for (i, (work, scene)) in works.into_iter().enumerate() {
        match create(work, true) {
            Ok(w) => wins.push(w),
            Err(e) => {
                wins.iter().for_each(destroy);
                return Err(e);
            }
        }
        scenes.push((i, scene));
    }
    let first = wins.first().map(|w| w.h);
    SESSION.with(|s| *s.borrow_mut() = Some(Session { wins, handler: Some(handler), down: false }));
    if !show(&scenes) {
        stop();
        return Err(E_OUTOFMEMORY.into());
    }
    if let Some(h) = first {
        // SAFETY: janela nossa e viva; se o Windows negar o foco, os botões continuam valendo.
        unsafe {
            let _ = SetForegroundWindow(h);
        }
    }
    Ok(())
}

/// Fecha a sessão, se houver.
pub fn stop() {
    let s = SESSION.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(s) = s {
        s.wins.iter().for_each(destroy);
    }
}

fn destroy(w: &Win) {
    // SAFETY: janela criada aqui, desta thread; destruir solta o mouse. Falhas não têm o que desfazer.
    unsafe {
        let _ = UnregisterHotKey(Some(w.h), ESC_HOTKEY);
        let _ = DestroyWindow(w.h);
    }
}

fn create(at: Rect, keyboard: bool) -> windows::core::Result<Win> {
    static CLASS: std::sync::Once = std::sync::Once::new();
    const NAME: PCWSTR = w!("devland.grid");
    let mut ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
    if !keyboard {
        ex |= WS_EX_NOACTIVATE;
    }
    // SAFETY: classe registrada uma vez com proc estático; a janela não recebe ponteiro nenhum.
    let h = unsafe {
        let module = GetModuleHandleW(None)?;
        CLASS.call_once(|| {
            let c = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: NAME, ..Default::default() };
            RegisterClassW(&c);
        });
        CreateWindowExW(ex, NAME, w!("frog-devland"), WS_POPUP, at.0, at.1, at.2 - at.0, at.3 - at.1, None, None, Some(module.into()), None)?
    };
    Ok(Win { h, at, dib: None, shown: false, cursor: Cursor::Arrow })
}

/// Entrega a entrada ao manipulador e aplica a resposta.
fn dispatch(h: HWND, input: Input) {
    let Some((i, mut f)) = SESSION.with(|s| {
        let mut s = s.try_borrow_mut().ok()?;
        let s = s.as_mut()?;
        let i = s.wins.iter().position(|w| w.h == h)?;
        Some((i, s.handler.take()?))
    }) else {
        return;
    };
    let r = f(i, input);
    SESSION.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.handler = Some(f);
        }
    });
    match r {
        Reply::Keep(c) => set_cursor(i, c),
        Reply::Show(scenes) => {
            show(&scenes);
        }
        Reply::Done => stop(),
    }
}

fn set_cursor(i: usize, c: Cursor) {
    SESSION.with(|s| {
        if let Some(w) = s.borrow_mut().as_mut().and_then(|s| s.wins.get_mut(i)) {
            w.cursor = c;
        }
    });
    // SAFETY: ponteiro do sistema (compartilhado, não se libera).
    unsafe { SetCursor(Some(load(c))) };
}

fn load(c: Cursor) -> HCURSOR {
    let id = match c {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Hand => IDC_HAND,
        Cursor::Move => IDC_SIZEALL,
        Cursor::Horizontal => IDC_SIZEWE,
        Cursor::Vertical => IDC_SIZENS,
        Cursor::DiagonalDown => IDC_SIZENWSE,
        Cursor::DiagonalUp => IDC_SIZENESW,
    };
    // SAFETY: ponteiro padrão do sistema.
    unsafe { LoadCursorW(None, id).unwrap_or_default() }
}

/// Desenha as cenas e põe na tela; `false` = faltou memória para alguma.
fn show(scenes: &[(usize, Scene)]) -> bool {
    let mut ok = true;
    for (i, scene) in scenes {
        // Sai da sessão enquanto desenha: `ShowWindow` manda mensagens à própria janela.
        let Some((h, at, dib, shown)) = SESSION.with(|s| {
            let mut s = s.borrow_mut();
            let w = s.as_mut()?.wins.get_mut(*i)?;
            w.cursor = scene.cursor;
            Some((w.h, w.at, w.dib.take(), w.shown))
        }) else {
            continue;
        };
        let (wd, hg) = (at.2 - at.0, at.3 - at.1);
        let Some(mut d) = dib.or_else(|| Dib::new(wd, hg)) else {
            ok = false;
            continue;
        };
        paint(&mut Canvas { px: d.pixels(), w: wd, h: hg }, scene);
        let (pos, size, src) = (POINT { x: at.0, y: at.1 }, SIZE { cx: wd, cy: hg }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        // SAFETY: janela e DC nossos e vivos; estruturas locais; o DIB tem exatamente `size`.
        unsafe {
            let _ = UpdateLayeredWindow(h, None, Some(&pos), Some(&size), Some(d.dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            if !shown {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
        }
        SESSION.with(|s| {
            if let Some(w) = s.borrow_mut().as_mut().and_then(|s| s.wins.get_mut(*i)) {
                w.dib = Some(d);
                w.shown = true;
            }
        });
    }
    if let Some((i, s)) = scenes.first() {
        set_cursor(*i, s.cursor);
    }
    ok
}

/// Troca o estado do botão; devolve o anterior.
fn set_down(on: bool) -> bool {
    SESSION.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(|s| std::mem::replace(&mut s.down, on)))).unwrap_or(false)
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16));
    let input = match msg {
        // Botão solto onde não vimos (outro app, tela de bloqueio): o arrasto acabou.
        WM_MOUSEMOVE if wp.0 & MK_LBUTTON.0 as usize == 0 && set_down(false) => Input::Lost,
        WM_MOUSEMOVE => Input::Move(at().0, at().1),
        WM_LBUTTONDOWN => {
            set_down(true);
            // SAFETY: janela nossa, desta thread; solto em WM_LBUTTONUP ou ao destruir.
            unsafe { SetCapture(h) };
            Input::Press(at().0, at().1)
        }
        WM_LBUTTONUP => {
            set_down(false);
            Input::Release(at().0, at().1)
        }
        // Alt+F4, monitores ou área de trabalho mudaram: a grade desenhada não vale mais.
        WM_CLOSE | WM_DISPLAYCHANGE => {
            stop();
            return LRESULT(0);
        }
        WM_SETTINGCHANGE if wp.0 == SPI_SETWORKAREA.0 as usize => {
            stop();
            return LRESULT(0);
        }
        WM_RBUTTONDOWN | WM_HOTKEY => Input::Cancel,
        WM_KEYDOWN if wp.0 == usize::from(VK_ESCAPE.0) => Input::Cancel,
        WM_KEYDOWN if wp.0 == usize::from(VK_RETURN.0) => Input::Confirm,
        WM_CAPTURECHANGED => Input::Lost,
        WM_SETCURSOR => {
            let c = SESSION.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref()?.wins.iter().find(|w| w.h == h).map(|w| w.cursor)));
            // SAFETY: ponteiro do sistema.
            unsafe { SetCursor(Some(load(c.unwrap_or_default()))) };
            return LRESULT(1);
        }
        // SAFETY: repasse dos argumentos recebidos do sistema.
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    };
    dispatch(h, input);
    if msg == WM_LBUTTONUP {
        // Depois do manipulador: o `Lost` que isto gera já encontra o arrasto resolvido.
        // SAFETY: só solta o mouse, se for nosso.
        unsafe {
            let _ = ReleaseCapture();
        }
    }
    LRESULT(0)
}

/// Imagem de 32 bits (BGRA pré-multiplicado) com o seu DC; liberados no `Drop`.
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    len: usize,
}

impl Dib {
    fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 || w > 16_384 || h > 16_384 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` local e completo; `bits` recebe a memória do DIB, viva enquanto `bmp` existir. Em
        // qualquer falha, o que foi criado é liberado aqui.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) if !bits.is_null() => {
                    let old = SelectObject(dc, bmp.into());
                    Some(Self { dc, bmp, old, bits: bits.cast(), len: w as usize * h as usize })
                }
                _ => {
                    let _ = DeleteDC(dc);
                    None
                }
            }
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: `bits` aponta para `len` pixels alinhados do DIB, exclusivo por `&mut self`; `GdiFlush`
        // garante que o GDI terminou de desenhar nele.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.len)
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: objetos criados em `new`, soltos uma vez, com o bitmap fora do DC.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Pixels BGRA pré-multiplicados, de cima para baixo.
struct Canvas<'a> {
    px: &'a mut [u32],
    w: i32,
    h: i32,
}

fn pack(b: u32, g: u32, r: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

/// `c` com cobertura `cov` (0..=255) sobre `dst` pré-multiplicado.
fn over(dst: u32, c: Rgba, cov: u32) -> u32 {
    let a = (u32::from(c[3]) * cov + 127) / 255;
    let mix = |s: u8, shift: u32| (u32::from(s) * a + ((dst >> shift) & 255) * (255 - a) + 127) / 255;
    pack(mix(c[2], 0), mix(c[1], 8), mix(c[0], 16), a + ((dst >> 24) * (255 - a) + 127) / 255)
}

impl Canvas<'_> {
    fn blend(&mut self, x: i32, y: i32, c: Rgba, cov: u32) {
        if cov > 0 && c[3] > 0 && x >= 0 && y >= 0 && x < self.w && y < self.h {
            let p = &mut self.px[y as usize * self.w as usize + x as usize];
            *p = over(*p, c, cov);
        }
    }

    fn shape(&mut self, s: &Shape) {
        let (l, t, r, b) = s.rect;
        let (w, h) = (r - l, b - t);
        if w <= 0 || h <= 0 {
            return;
        }
        let rad = s.radius.clamp(0, w.min(h) / 2);
        let bw = if s.border[3] == 0 { 0 } else { s.width.clamp(0, w.min(h) / 2) };
        // O fundo é quase todo uniforme: a última mistura costuma valer para o próximo pixel.
        let mut last = (0, over(0, s.fill, 255));
        for y in t.max(0)..b.min(self.h) {
            let dy = (y - t).min(b - 1 - y);
            let row = y as usize * self.w as usize;
            let mut x = l.max(0);
            while x < r.min(self.w) {
                let dx = (x - l).min(r - 1 - x);
                if dx < rad && dy < rad {
                    // Canto: distância ao centro do arco (px no meio), com 1 px de suavização.
                    let (cx, cy) = (rad as f32 - dx as f32 - 0.5, rad as f32 - dy as f32 - 0.5);
                    let d = (cx * cx + cy * cy).sqrt();
                    let cov = |radius: f32| ((radius - d + 0.5).clamp(0.0, 1.0) * 255.0) as u32;
                    let outer = cov(rad as f32);
                    let inner = if bw == 0 { outer } else { cov((rad - bw) as f32) };
                    self.blend(x, y, s.fill, inner);
                    self.blend(x, y, s.border, outer - inner.min(outer));
                } else if dx < bw || dy < bw {
                    self.blend(x, y, s.border, 255);
                } else if s.fill[3] == 0 && dy >= rad && x - l >= rad.max(bw) {
                    // Miolo vazio: pula até o contorno da direita.
                    x = (x + 1).max(r - bw);
                    continue;
                } else if s.fill[3] > 0 {
                    // `x` e `y` já estão dentro da tela (limites dos laços).
                    let p = &mut self.px[row + x as usize];
                    if *p != last.0 {
                        last = (*p, over(*p, s.fill, 255));
                    }
                    *p = last.1;
                }
                x += 1;
            }
        }
    }
}

fn paint(c: &mut Canvas<'_>, s: &Scene) {
    c.px.fill(over(0, s.veil, 255));
    for p in &s.pieces {
        match p {
            Piece::Shape(sh) => c.shape(sh),
            Piece::Label(l) => draw_label(c, l),
        }
    }
}

/// Texto: o GDI não escreve alfa, então desenha branco no preto à parte e usa o brilho como cobertura.
fn draw_label(c: &mut Canvas<'_>, l: &Label) {
    let (w, h) = (l.rect.2 - l.rect.0, l.rect.3 - l.rect.1);
    let Some(mut d) = Dib::new(w, h) else { return };
    d.pixels().fill(0);
    let mut text: Vec<u16> = l.text.encode_utf16().collect();
    let face = HSTRING::from("Segoe UI Variable Text");
    // SAFETY: DC e fonte locais, a fonte sai do DC antes de ser apagada; `text` e o RECT vivem durante a chamada.
    unsafe {
        let font = CreateFontW(-l.size, 0, 0, 0, if l.strong { 600 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, &face);
        let old = SelectObject(d.dc, font.into());
        SetBkMode(d.dc, TRANSPARENT);
        SetTextColor(d.dc, COLORREF(0x00FF_FFFF));
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        DrawTextW(d.dc, &mut text, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        SelectObject(d.dc, old);
        let _ = DeleteObject(font.into());
    }
    for (i, p) in d.pixels().iter().enumerate() {
        let i = i as i32;
        c.blend(l.rect.0 + i % w, l.rect.1 + i / w, l.color, (p >> 8) & 255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &Scene, w: i32, h: i32) -> Vec<u32> {
        let mut px = vec![0xDEAD_BEEF; (w * h) as usize];
        paint(&mut Canvas { px: &mut px, w, h }, s);
        px
    }

    #[test]
    fn paints_premultiplied() {
        let shape = Shape { rect: (2, 2, 18, 18), radius: 0, fill: [255, 0, 0, 128], border: [0, 0, 255, 255], width: 2 };
        let px = run(&Scene { veil: [0, 0, 0, 100], pieces: vec![shape.into()], ..Scene::default() }, 20, 20);
        let at = |x: usize, y: usize| px[y * 20 + x];
        assert_eq!(at(0, 0), 100 << 24, "véu: preto pré-multiplicado");
        assert_eq!((at(2, 2), at(17, 17), at(3, 10)), (0xFF00_00FF, 0xFF00_00FF, 0xFF00_00FF), "contorno azul");
        let mid = at(10, 10);
        assert!((mid >> 16) & 255 == 128 && mid & 255 == 0 && (mid >> 24) > 128, "{mid:08x}");
    }

    #[test]
    fn empty_middle_and_round_corners() {
        let shape = Shape { rect: (0, 0, 40, 30), radius: 8, fill: [0; 4], border: [255; 4], width: 2 };
        let px = run(&Scene { pieces: vec![shape.into()], ..Scene::default() }, 40, 30);
        let at = |x: usize, y: usize| px[y * 40 + x];
        assert_eq!(at(0, 0), 0, "canto vazado");
        assert_eq!(at(20, 15), 0, "miolo vazio");
        for (x, y) in [(0, 15), (1, 15), (38, 15), (39, 15), (20, 0), (20, 29)] {
            assert_eq!(at(x, y), u32::MAX, "contorno em {x},{y}");
        }
        assert_eq!((at(2, 15), at(37, 15)), (0, 0), "só 2 px");
    }

    #[test]
    fn outside_is_clipped() {
        let shape = Shape { rect: (-50, -50, 5, 5), radius: 4, fill: [255; 4], border: [255; 4], width: 1 };
        let px = run(&Scene { pieces: vec![shape.into()], ..Scene::default() }, 10, 10);
        assert_eq!((px[0], px[99]), (u32::MAX, 0));
    }
}
