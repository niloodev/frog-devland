//! Thread `devland-winevents` (sem polling): hooks de janela para saber (1) quando o desktop vai ao
//! primeiro plano ("mostrar área de trabalho", Win+D — as ilhas sobem acima dele) e (2) quando todas as
//! ilhas vigiadas ficam inteiramente cobertas por outras janelas (ninguém as vê: pausar coleta).
//! Rajadas de eventos são agrupadas por um timer one-shot de [`COALESCE_MS`]; "coberta" só é avisada
//! depois de [`COVER_DELAY_MS`] (trocar de janela não pausa/retoma a cada clique); "visível", na hora.
//! Movimento de janela (`LOCATIONCHANGE`) só é ouvido no processo em primeiro plano e só com ilhas
//! vigiadas — o cursor não acorda a thread.
//! Com [`watch_windows`] ligado (aba Processos › Apps à vista), as mesmas rajadas viram
//! [`Event::Windows`] e o título das janelas (`NAMECHANGE`) também é ouvido.
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::{RawHwnd, SurfaceHwnd};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, GA_ROOT, GW_HWNDPREV, GWL_EXSTYLE, GetAncestor,
    GetClassNameW, GetForegroundWindow, GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, KillTimer, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, RegisterWindowMessageW, SetTimer, TranslateMessage, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_QUIT, WM_TIMER, WS_EX_TRANSPARENT,
};
use windows::core::w;

/// Janela de agrupamento de eventos.
pub const COALESCE_MS: u32 = 150;
/// Tempo coberta antes de avisar `Covered(true)`.
pub const COVER_DELAY_MS: u32 = 3000;

/// O que mudou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Desktop em primeiro plano (Win+D) ou não.
    Desktop(bool),
    /// Todas as ilhas vigiadas estão inteiramente cobertas (ou não).
    Covered(bool),
    /// A janela em primeiro plano mudou (tira as ilhas da frente depois do atalho).
    Foreground,
    /// Janelas de topo apareceram, sumiram, minimizaram ou trocaram de título (só com [`watch_windows`]).
    Windows,
}

type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// Ilhas vigiadas (HWNDs nossos).
static WATCH: Mutex<Vec<RawHwnd>> = Mutex::new(Vec::new());
static WATCH_TID: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static SINK: std::cell::RefCell<Option<Sink>> = const { std::cell::RefCell::new(None) };
    static DESKTOP: Cell<bool> = const { Cell::new(false) };
    /// Última janela em primeiro plano (para `Foreground`).
    static LAST_FG: Cell<isize> = const { Cell::new(0) };
    static COVERED: Cell<bool> = const { Cell::new(false) };
    /// Ids dos timers de thread armados (0 = nenhum): agrupamento e atraso de "coberta".
    static COALESCE: Cell<usize> = const { Cell::new(0) };
    static COVER: Cell<usize> = const { Cell::new(0) };
    /// Hook de `LOCATIONCHANGE` e o processo dele (0 = nenhum).
    static LOCATION: Cell<(isize, u32)> = const { Cell::new((0, 0)) };
    /// Hook de `NAMECHANGE` (0 = nenhum; só com [`watch_windows`]).
    static NAMES: Cell<isize> = const { Cell::new(0) };
    /// Alguma janela mudou desde a última avaliação (para `Event::Windows`).
    static DIRTY: Cell<bool> = const { Cell::new(false) };
}

/// Quem usa quer saber das janelas de topo (`Event::Windows`).
static WINDOWS_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Liga/desliga [`Event::Windows`] (e o hook de títulos). Ligar manda um `Windows` logo em seguida.
/// Só posta se mudou (chamar a cada `subscription` é barato).
pub fn watch_windows(on: bool) {
    if WINDOWS_WANTED.swap(on, Ordering::SeqCst) == on {
        return;
    }
    let tid = WATCH_TID.load(Ordering::SeqCst);
    if tid != 0 {
        // SAFETY: só posta mensagem; thread morta = erro ignorado.
        let _ = unsafe { PostThreadMessageW(tid, wm_recheck(), WPARAM(2), LPARAM(0)) };
    }
}

/// Liga/desliga o hook de `NAMECHANGE` conforme [`watch_windows`] (nesta thread).
fn sync_names_hook() {
    let want = WINDOWS_WANTED.load(Ordering::SeqCst);
    let cur = NAMES.get();
    if want == (cur != 0) {
        return;
    }
    // SAFETY: (un)hook com proc estático, nesta thread (OUTOFCONTEXT: o laço de `run` despacha).
    unsafe {
        if cur != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(cur as *mut _));
            NAMES.set(0);
        } else {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            NAMES.set(SetWinEventHook(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, None, Some(on_event), 0, 0, flags).0 as isize);
        }
    }
}

/// Mensagem "reavaliar" (a lista vigiada mudou).
fn wm_recheck() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    // SAFETY: só registra/consulta um id de mensagem pelo nome (string estática).
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("frog-devland.winevents.recheck")) })
}

/// Troca as ilhas vigiadas (para "coberta"); reavalia em seguida. Não bloqueia.
pub fn watch(islands: Vec<RawHwnd>) {
    *WATCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = islands;
    let tid = WATCH_TID.load(Ordering::SeqCst);
    if tid != 0 {
        // SAFETY: só posta mensagem; thread morta = erro ignorado.
        let _ = unsafe { PostThreadMessageW(tid, wm_recheck(), WPARAM(0), LPARAM(0)) };
    }
}

/// Ilha à frente pelo atalho: só então a troca de primeiro plano vira `Foreground` (em idle, zero mensagens).
static FRONT_ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Liga/desliga o aviso `Foreground`. Ao desligar, reavalia a cobertura do zero (a ilha voltou para o
/// fundo: se um jogo a cobre, `Covered(true)` volta a ser enviado e a coleta pausa).
pub fn set_front(on: bool) {
    FRONT_ARMED.store(on, Ordering::SeqCst);
    let tid = WATCH_TID.load(Ordering::SeqCst);
    if tid != 0 && !on {
        // SAFETY: só posta mensagem; thread morta = erro ignorado.
        let _ = unsafe { PostThreadMessageW(tid, wm_recheck(), WPARAM(1), LPARAM(0)) };
    }
}

/// `h` é o desktop (`Progman`/`WorkerW`), sem alocar.
fn is_desktop(h: HWND) -> bool {
    const PROGMAN: &[u16] = &[80, 114, 111, 103, 109, 97, 110];
    const WORKERW: &[u16] = &[87, 111, 114, 107, 101, 114, 87];
    let mut buf = [0u16; 16];
    // SAFETY: consulta pura sobre HWND possivelmente morto (falha → 0); buffer local.
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    let c = &buf[..n.min(buf.len())];
    c == PROGMAN || c == WORKERW
}

fn send(e: Event) {
    if let Some(s) = SINK.with_borrow(Clone::clone) {
        s(e);
    }
}

/// `r` contém `i` inteiro (e `i` não é vazio).
fn contains(r: RECT, i: RECT) -> bool {
    r.left <= i.left && r.top <= i.top && r.right >= i.right && r.bottom >= i.bottom && i.right > i.left
}

/// `true` se alguma janela visível acima de `island` na ordem Z cobre o retângulo dela inteiro. Sobe a
/// ordem Z a partir da ilha (curto: ela vive no fundo, mas para na 1ª que cobre).
fn covered(island: RawHwnd) -> bool {
    // HWND reciclado por outro processo não conta (ilha fechou entre o `watch` e aqui).
    let Some(isl) = SurfaceHwnd::new(island) else { return false };
    let isl = isl.hwnd();
    let mut rect = RECT::default();
    // SAFETY: HWND nosso e vivo; `rect` local.
    if unsafe { GetWindowRect(isl, &mut rect) }.is_err() {
        return false;
    }
    // SAFETY: consulta pura.
    let me = unsafe { GetCurrentProcessId() };
    // SAFETY: `GetWindow` só consulta a ordem Z; HWNDs de terceiros podem morrer no meio (falhas →
    // janela ignorada; fim da lista → Err).
    let mut h = unsafe { GetWindow(isl, GW_HWNDPREV) };
    while let Ok(w) = h {
        if w.0.is_null() {
            break;
        }
        // SAFETY: consultas puras sobre HWND de terceiros; locais válidos. Mais baratas primeiro.
        unsafe {
            let mut r = RECT::default();
            if IsWindowVisible(w).as_bool() && !IsIconic(w).as_bool() && GetWindowRect(w, &mut r).is_ok() && contains(r, rect) {
                let mut pid = 0u32;
                GetWindowThreadProcessId(w, Some(&mut pid));
                let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
                let mut cloaked = 0u32;
                let _ = DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
                // Nossas janelas, overlays que deixam o clique passar e o desktop não "cobrem".
                if pid != me && ex & WS_EX_TRANSPARENT.0 == 0 && cloaked == 0 && !is_desktop(w) {
                    return true;
                }
            }
            h = GetWindow(w, GW_HWNDPREV);
        }
    }
    false
}

/// Timer de thread one-shot em `slot` (re-arma se já armado). Falha → avalia na hora.
fn set_timer(slot: &'static std::thread::LocalKey<Cell<usize>>, ms: u32) -> bool {
    if slot.get() != 0 {
        return true;
    }
    // SAFETY: timer de thread (sem HWND); chega como WM_TIMER no loop de `run`.
    let id = unsafe { SetTimer(None, 0, ms, None) };
    slot.set(id);
    id != 0
}

fn kill(slot: &'static std::thread::LocalKey<Cell<usize>>) {
    let id = slot.replace(0);
    if id != 0 {
        // SAFETY: id devolvido por `SetTimer` nesta thread.
        let _ = unsafe { KillTimer(None, id) };
    }
}

/// Reavalia desktop e cobertura; envia só mudanças ("coberta" depois de [`COVER_DELAY_MS`]).
fn evaluate(from_cover_timer: bool) {
    // SAFETY: consulta pura.
    let fg = unsafe { GetForegroundWindow() };
    let d = is_desktop(fg);
    if LAST_FG.replace(fg.0 as isize) != fg.0 as isize && FRONT_ARMED.load(Ordering::SeqCst) {
        send(Event::Foreground);
    }
    if DESKTOP.replace(d) != d {
        send(Event::Desktop(d));
    }
    sync_location_hook(fg);
    if DIRTY.replace(false) && WINDOWS_WANTED.load(Ordering::SeqCst) {
        send(Event::Windows);
    }
    let islands = WATCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let cov = !islands.is_empty() && islands.iter().all(|&h| covered(h));
    if !cov {
        kill(&COVER);
        if COVERED.replace(false) {
            send(Event::Covered(false));
        }
    } else if !COVERED.get() && (from_cover_timer || !set_timer(&COVER, COVER_DELAY_MS)) {
        // Prazo vencido ainda coberta (ou sem timer): avisa.
        COVERED.set(true);
        send(Event::Covered(true));
    }
}

/// `LOCATIONCHANGE` só do processo em primeiro plano (maximizar/arrastar a janela ativa), e só com
/// ilhas vigiadas; o cursor e janelas de fundo não acordam a thread.
fn sync_location_hook(fg: HWND) {
    let watching = !WATCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty();
    let mut pid = 0u32;
    if watching {
        // SAFETY: consulta pura.
        unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    }
    let (hook, cur) = LOCATION.get();
    if cur == pid && (hook != 0) == (pid != 0) {
        return;
    }
    // SAFETY: (un)hook com proc estático, nesta thread (OUTOFCONTEXT exige loop aqui: há).
    unsafe {
        if hook != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(hook as *mut _));
        }
        let new = if pid != 0 {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_event), pid, 0, flags).0 as isize
        } else {
            0
        };
        LOCATION.set((new, if new != 0 { pid } else { 0 }));
    }
}

/// Arma o agrupamento (uma vez por rajada).
fn arm() {
    if !set_timer(&COALESCE, COALESCE_MS) {
        evaluate(false);
    }
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    // Só janelas de topo (filhas não mudam a cobertura).
    // SAFETY: consulta pura.
    if ev != EVENT_SYSTEM_FOREGROUND && unsafe { GetAncestor(h, GA_ROOT) } != h {
        return;
    }
    // Títulos: só com a lista à vista e só de janelas visíveis (as ocultas não estão na barra).
    // SAFETY: consulta pura.
    if ev == EVENT_OBJECT_NAMECHANGE && (!WINDOWS_WANTED.load(Ordering::SeqCst) || !unsafe { IsWindowVisible(h) }.as_bool()) {
        return;
    }
    if ev != EVENT_OBJECT_LOCATIONCHANGE {
        DIRTY.set(true);
    }
    arm();
}

/// Mantém a thread viva; `Drop` encerra (WM_QUIT) e remove os hooks.
pub struct WinEvents {
    tid: Arc<AtomicU32>,
}

impl Drop for WinEvents {
    fn drop(&mut self) {
        let tid = self.tid.load(Ordering::SeqCst);
        if tid != 0 {
            // SAFETY: só posta mensagem; thread morta = erro ignorado.
            let _ = unsafe { PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// Inicia a thread; `sink` recebe [`Event`]s (só mudanças).
pub fn spawn(sink: impl Fn(Event) + Send + Sync + 'static) -> std::io::Result<WinEvents> {
    let tid = Arc::new(AtomicU32::new(0));
    let t2 = tid.clone();
    let sink: Sink = Arc::new(sink);
    let (ready, wait) = std::sync::mpsc::sync_channel::<()>(1);
    std::thread::Builder::new().name("devland-winevents".into()).stack_size(128 * 1024).spawn(move || run(sink, &t2, &ready))?;
    // Só devolve com o tid publicado e a fila criada: um Drop logo depois não perde o WM_QUIT.
    let _ = wait.recv();
    Ok(WinEvents { tid })
}

fn run(sink: Sink, tid: &AtomicU32, ready: &std::sync::mpsc::SyncSender<()>) {
    // Faixas globais (raras): primeiro plano, fim de arrastar, minimizar, destruir/mostrar/ocultar,
    // cloak (área de trabalho virtual, apps suspensos). `LOCATIONCHANGE` é à parte (só o processo ativo).
    const HOOKS: [(u32, u32); 5] = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ];
    SINK.set(Some(sink));
    // SAFETY: hooks OUTOFCONTEXT com proc estático, removidos ao sair; loop padrão desta thread;
    // `PeekMessageW` só cria a fila desta thread; os timers são desta thread.
    unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let me = GetCurrentThreadId();
        tid.store(me, Ordering::SeqCst);
        WATCH_TID.store(me, Ordering::SeqCst);
        let _ = ready.send(());
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let hooks: Vec<HWINEVENTHOOK> = HOOKS.iter().map(|&(a, b)| SetWinEventHook(a, b, None, Some(on_event), 0, 0, flags)).collect();
        sync_names_hook();
        evaluate(false);
        let recheck = wm_recheck();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            // 0 = WM_QUIT, -1 = erro: sai (sem girar em falso).
            if msg.hwnd.0.is_null() && msg.message == WM_TIMER {
                // Só os nossos timers; `WM_TIMER` de thread forjado é descartado (nunca despachado).
                let id = msg.wParam.0;
                if id != 0 && id == COALESCE.get() {
                    kill(&COALESCE);
                    evaluate(false);
                } else if id != 0 && id == COVER.get() {
                    kill(&COVER);
                    evaluate(true);
                }
                continue;
            }
            if msg.hwnd.0.is_null() && msg.message == recheck {
                // wParam 1 = esquece "coberta" (o app despausou): o atraso de 3 s rearma e reenvia.
                if msg.wParam.0 == 1 {
                    COVERED.set(false);
                }
                // wParam 2 = `watch_windows` mudou: (des)liga o hook de títulos e manda a lista atual.
                if msg.wParam.0 == 2 {
                    sync_names_hook();
                    DIRTY.set(true);
                }
                arm(); // pelo agrupamento: uma rajada de rechecks vira uma avaliação
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        for h in hooks {
            if !h.is_invalid() {
                let _ = UnhookWinEvent(h);
            }
        }
        let names = NAMES.replace(0);
        if names != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(names as *mut _));
        }
        let (loc, _) = LOCATION.replace((0, 0));
        if loc != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(loc as *mut _));
        }
        kill(&COALESCE);
        kill(&COVER);
        let _ = WATCH_TID.compare_exchange(me, 0, Ordering::SeqCst, Ordering::SeqCst);
    }
    SINK.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containment() {
        let i = RECT { left: 100, top: 100, right: 300, bottom: 300 };
        assert!(contains(RECT { left: 0, top: 0, right: 400, bottom: 400 }, i));
        assert!(!contains(RECT { left: 150, top: 0, right: 400, bottom: 400 }, i), "parcial não cobre");
    }
}
