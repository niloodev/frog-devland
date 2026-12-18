//! Thread `devland-display`: janela top-level oculta + `GetMessageW` (dorme sem eventos). Avisa quando
//! monitores mudam (`WM_DISPLAYCHANGE`), quando o tema do Windows muda (`WM_SETTINGCHANGE`: claro/escuro,
//! cor de destaque, efeitos de transparência — cores via WinRT `UISettings`, só envia se mudou) e quando
//! a tela apaga/acende ou a sessão é bloqueada/desbloqueada (ninguém vê as ilhas: pausar coleta).
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Atalhos globais (Win+Shift+D e G). A instância de teste os desliga para não roubar os da padrão.
static HOTKEYS: AtomicBool = AtomicBool::new(true);

/// Liga ou desliga os atalhos globais; vale para o próximo [`spawn`].
pub fn set_hotkeys(on: bool) {
    HOTKEYS.store(on, Ordering::Relaxed);
}

use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    POWERBROADCAST_SETTING, RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    MSG, PBT_POWERSETTINGCHANGE, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, RegisterClassW, SetTimer,
    TranslateMessage, WM_DISPLAYCHANGE, WM_POWERBROADCAST, WM_QUIT, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_POPUP, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};
use windows::core::w;

/// Aparência do sistema (cores sRGB, alpha reto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemTheme {
    /// Apps em modo escuro.
    pub dark: bool,
    /// Cor de destaque.
    pub accent: [u8; 4],
    /// Destaque claro (preenchimento no escuro).
    pub accent_light: [u8; 4],
    /// Destaque escuro (preenchimento no claro).
    pub accent_dark: [u8; 4],
    /// "Efeitos de transparência" ligados (a barra do Windows fica acrílica).
    pub transparency: bool,
}

/// O que mudou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Monitores conectados/resolução/DPI mudaram: reposicionar.
    Displays,
    /// Aparência do sistema (também enviada uma vez ao iniciar).
    Theme(SystemTheme),
    /// Alguém pode ver a tela: `false` com a tela apagada ou a sessão bloqueada.
    Screen(bool),
    /// Atalho global (Win+Shift+D) pressionado.
    Hotkey,
    /// O atalho já é de outro programa (não registrou).
    HotkeyTaken,
    /// Atalho do modo layout (Win+Shift+G).
    Layout,
}

/// Aparência atual do sistema; `None` se o WinRT não responder.
pub fn system_theme() -> Option<SystemTheme> {
    read_theme(&UISettings::new().ok()?)
}

fn read_theme(ui: &UISettings) -> Option<SystemTheme> {
    let get = |t: UIColorType| ui.GetColorValue(t).ok().map(|c| [c.R, c.G, c.B, c.A]);
    let bg = get(UIColorType::Background)?;
    Some(SystemTheme {
        // Fundo do sistema escuro = modo escuro dos apps.
        dark: u32::from(bg[0]) + u32::from(bg[1]) + u32::from(bg[2]) < 3 * 128,
        accent: get(UIColorType::Accent)?,
        accent_light: get(UIColorType::AccentLight2)?,
        accent_dark: get(UIColorType::AccentDark1)?,
        transparency: ui.AdvancedEffectsEnabled().unwrap_or(true),
    })
}

type Sink = Arc<dyn Fn(Event) + Send + Sync>;

thread_local! {
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
    static LAST: Cell<Option<SystemTheme>> = const { Cell::new(None) };
    /// `UISettings` criado uma vez por thread (ativação WinRT só no início).
    static UI: RefCell<Option<UISettings>> = const { RefCell::new(None) };
    /// (tela acesa, sessão desbloqueada); o último enviado em `Screen`.
    static SCREEN: Cell<(bool, bool, bool)> = const { Cell::new((true, true, true)) };
}

/// Mantém a thread viva; `Drop` encerra.
pub struct Display {
    tid: Arc<AtomicU32>,
}

impl Drop for Display {
    fn drop(&mut self) {
        let tid = self.tid.load(Ordering::SeqCst);
        if tid != 0 {
            // SAFETY: só posta mensagem; thread morta = erro ignorado.
            let _ = unsafe { PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

fn emit(e: Event) {
    // Clona e chama fora do empréstimo (o sink pode demorar; não reentra aqui).
    if let Some(s) = SINK.with_borrow(Clone::clone) {
        s(e);
    }
}

/// Relê a aparência e envia só se mudou (qualquer `WM_SETTINGCHANGE` serve de gatilho: barato e sem
/// depender do nome da área, que varia entre versões).
fn refresh_theme() {
    let t = UI.with_borrow_mut(|ui| {
        if ui.is_none() {
            *ui = UISettings::new().ok();
        }
        ui.as_ref().and_then(read_theme)
    });
    if let Some(t) = t
        && LAST.replace(Some(t)) != Some(t)
    {
        emit(Event::Theme(t));
    }
}

/// Id do atalho global.
const HOTKEY_ID: i32 = 1;
/// Win+Shift+G: modo layout (grade). Win+L trava a sessão mesmo com Shift.
const LAYOUT_ID: i32 = 2;

/// Timer de janela que agrupa rajadas de `WM_SETTINGCHANGE`.
const SETTINGS_TIMER: usize = 1;
/// Janela de agrupamento (ms).
const SETTINGS_MS: u32 = 150;

/// Atualiza um dos dois sinais (tela, sessão) e envia `Screen` se o resultado mudou.
fn set_screen(display_on: Option<bool>, unlocked: Option<bool>) {
    let (mut on, mut un, last) = SCREEN.get();
    on = display_on.unwrap_or(on);
    un = unlocked.unwrap_or(un);
    let now = on && un;
    SCREEN.set((on, un, now));
    if now != last {
        emit(Event::Screen(now));
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE => emit(Event::Displays),
        windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY if wp.0 == HOTKEY_ID as usize => emit(Event::Hotkey),
        windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY if wp.0 == LAYOUT_ID as usize => emit(Event::Layout),
        // Rajadas (troca de tema manda várias): agrupa e relê uma vez no `WM_TIMER`.
        WM_SETTINGCHANGE => {
            // SAFETY: timer da própria janela (re-armar só reinicia o prazo).
            unsafe { SetTimer(Some(h), SETTINGS_TIMER, SETTINGS_MS, None) };
        }
        WM_TIMER if wp.0 == SETTINGS_TIMER => {
            // SAFETY: timer da própria janela.
            let _ = unsafe { KillTimer(Some(h), SETTINGS_TIMER) };
            refresh_theme();
        }
        WM_POWERBROADCAST if wp.0 == PBT_POWERSETTINGCHANGE as usize && lp.0 != 0 => {
            let p = lp.0 as *const POWERBROADCAST_SETTING;
            // SAFETY: vindo do sistema, com PBT_POWERSETTINGCHANGE o lParam aponta para um
            // POWERBROADCAST_SETTING válido durante a mensagem (cabeçalho + `DataLength` bytes). Lê só
            // os campos, sem referência ao struct todo; o payload do estado do display é um DWORD
            // (`DataLength` conferido) lido sem exigir alinhamento.
            let (guid, len, state) = unsafe {
                let guid = std::ptr::addr_of!((*p).PowerSetting).read_unaligned();
                let len = std::ptr::addr_of!((*p).DataLength).read_unaligned();
                let state = if len as usize == size_of::<u32>() { std::ptr::addr_of!((*p).Data).cast::<u32>().read_unaligned() } else { 1 };
                (guid, len, state)
            };
            if guid == GUID_CONSOLE_DISPLAY_STATE && len as usize == size_of::<u32>() {
                // 0 = apagada, 1 = acesa, 2 = esmaecida (ainda visível).
                set_screen(Some(state != 0), None);
            }
        }
        WM_WTSSESSION_CHANGE => match wp.0 as u32 {
            WTS_SESSION_LOCK => set_screen(None, Some(false)),
            WTS_SESSION_UNLOCK => set_screen(None, Some(true)),
            _ => {}
        },
        _ => {}
    }
    // SAFETY: repasse padrão com os mesmos argumentos recebidos.
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

/// Inicia a thread; `sink` recebe os eventos (na thread `devland-display`). Envia a aparência atual de início.
pub fn spawn(sink: impl Fn(Event) + Send + Sync + 'static) -> std::io::Result<Display> {
    let tid = Arc::new(AtomicU32::new(0));
    let t2 = tid.clone();
    let sink: Sink = Arc::new(sink);
    let (ready, wait) = std::sync::mpsc::sync_channel::<()>(1);
    std::thread::Builder::new().name("devland-display".into()).stack_size(256 * 1024).spawn(move || run(sink, &t2, &ready))?;
    // Só devolve com o tid publicado e a fila criada: um Drop logo depois não perde o WM_QUIT.
    let _ = wait.recv();
    Ok(Display { tid })
}

fn run(sink: Sink, tid: &AtomicU32, ready: &std::sync::mpsc::SyncSender<()>) {
    SINK.set(Some(sink));
    // SAFETY: registro de classe/janela com wndproc estático; loop padrão Win32; os registros de
    // notificação e a janela são desfeitos nesta mesma thread ao sair; `PeekMessageW` só cria a fila.
    unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        tid.store(GetCurrentThreadId(), Ordering::SeqCst);
        let _ = ready.send(());
        let inst = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w!("FrogDevlandDisplay");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class, ..Default::default() });
        // Top-level oculta: message-only não recebe broadcasts (DISPLAYCHANGE/SETTINGCHANGE).
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("devland-display"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)
        else {
            return;
        };
        let power = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE).ok();
        let wts = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).is_ok();
        // Win+Shift+D: traz as ilhas para a frente (sem tecla F: teclado do usuário pede Fn).
        use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey};
        let keys = HOTKEYS.load(Ordering::Relaxed);
        let hotkey = keys && RegisterHotKey(Some(hwnd), HOTKEY_ID, MOD_WIN | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'D')).is_ok();
        if keys && !hotkey {
            emit(Event::HotkeyTaken);
        }
        let layout = keys && RegisterHotKey(Some(hwnd), LAYOUT_ID, MOD_WIN | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'G')).is_ok();
        refresh_theme();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            // 0 = WM_QUIT, -1 = erro: sai (sem girar em falso).
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(p) = power {
            let _ = UnregisterPowerSettingNotification(p);
        }
        if wts {
            let _ = WTSUnRegisterSessionNotification(hwnd);
        }
        if hotkey {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
        }
        if layout {
            let _ = UnregisterHotKey(Some(hwnd), LAYOUT_ID);
        }
        let _ = DestroyWindow(hwnd);
    }
    SINK.set(None);
}
