//! Menu de contexto nativo do Windows (visual do Win11) no cursor. [`popup`] bloqueia: chamar numa
//! thread curta (`devland-menu`). Claro/escuro via `SetPreferredAppMode` do `uxtheme` (ordinal 135, sem
//! nome público; o mesmo do Explorer); sem ele, o menu fica claro.
use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow, GetCursorPos, MF_GRAYED, MF_SEPARATOR, MF_STRING, PostMessageW,
    SetForegroundWindow, SetMenuDefaultItem, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, WINDOW_EX_STYLE, WM_NULL, WS_EX_TOOLWINDOW,
    WS_POPUP,
};
use windows::core::{HSTRING, PCSTR, w};

/// Item do menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// Ação (`id` ≠ 0); desabilitada fica cinza.
    Action {
        /// Devolvido por [`popup`].
        id: u32,
        /// Texto.
        label: String,
        /// Clicável.
        enabled: bool,
    },
    /// Linha divisória.
    Separator,
    /// Ação com marca (✓ quando `checked`).
    Check {
        /// Devolvido por [`popup`].
        id: u32,
        /// Texto.
        label: String,
        /// Marcado.
        checked: bool,
    },
    /// Submenu.
    Sub {
        /// Texto.
        label: String,
        /// Itens.
        items: Vec<Item>,
    },
}

/// Acrescenta `items` a `menu` (submenus recursivos, até 3 níveis; o Windows destrói os filhos com o pai).
///
/// # Safety
/// `menu` deve ser um menu vivo criado por esta thread.
unsafe fn build(menu: windows::Win32::UI::WindowsAndMessaging::HMENU, items: &[Item], depth: u8) {
    use windows::Win32::UI::WindowsAndMessaging::{MF_CHECKED, MF_POPUP};
    for it in items {
        // SAFETY: contrato da função; textos vivos durante `AppendMenuW` (o menu copia).
        unsafe {
            match it {
                Item::Separator => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                }
                Item::Action { id, label, enabled } => {
                    let t = HSTRING::from(label.as_str());
                    let flags = if *enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
                    let _ = AppendMenuW(menu, flags, *id as usize, &t);
                }
                Item::Check { id, label, checked } => {
                    let t = HSTRING::from(label.as_str());
                    let flags = if *checked { MF_STRING | MF_CHECKED } else { MF_STRING };
                    let _ = AppendMenuW(menu, flags, *id as usize, &t);
                }
                Item::Sub { label, items } if depth < 3 => {
                    if let Ok(sub) = CreatePopupMenu() {
                        build(sub, items, depth + 1);
                        let t = HSTRING::from(label.as_str());
                        // Não anexado = o pai não o destrói: destrói aqui.
                        if AppendMenuW(menu, MF_STRING | MF_POPUP, sub.0 as usize, &t).is_err() {
                            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(sub);
                        }
                    }
                }
                Item::Sub { .. } => {}
            }
        }
    }
}

type SetMode = unsafe extern "system" fn(i32) -> i32;
type Flush = unsafe extern "system" fn();

/// `SetPreferredAppMode`/`FlushMenuThemes` do `uxtheme`, carregado uma vez e mantido (o modo vale
/// enquanto a DLL estiver no processo).
fn uxtheme() -> Option<(SetMode, Flush)> {
    static F: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
    let (s, f) = (*F.get_or_init(|| {
        // SAFETY: `uxtheme.dll` só de System32, nunca liberada (fica carregada de propósito); só lê os
        // endereços dos ordinais 135 e 136.
        unsafe {
            let lib = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let set = GetProcAddress(lib, PCSTR(135usize as *const u8))?;
            let flush = GetProcAddress(lib, PCSTR(136usize as *const u8))?;
            Some((set as usize, flush as usize))
        }
    }))?;
    // SAFETY: endereços vindos de `GetProcAddress` acima, da DLL que nunca é liberada; ordinais 135
    // (`SetPreferredAppMode(mode) -> mode`) e 136 (`FlushMenuThemes()`) têm essas assinaturas desde o
    // Windows 10 1903.
    Some(unsafe { (std::mem::transmute::<usize, SetMode>(s), std::mem::transmute::<usize, Flush>(f)) })
}

/// Modo de app do `uxtheme` (menus claros/escuros).
fn set_menu_theme(dark: bool) {
    if let Some((set, flush)) = uxtheme() {
        // SAFETY: funções válidas (ver `uxtheme`); argumentos por valor.
        unsafe {
            set(if dark { 2 } else { 3 }); // ForceDark / ForceLight
            flush();
        }
    }
}

/// Mostra o menu no cursor; `default` em negrito. Devolve o `id` escolhido (`None` = fechou sem escolher).
pub fn popup(items: &[Item], default: Option<u32>, dark: bool) -> Option<u32> {
    set_menu_theme(dark);
    // SAFETY: janela e menu criados e destruídos nesta thread, em todos os caminhos; textos vivos durante
    // `AppendMenuW` (o menu copia); `TrackPopupMenuEx` roda o laço modal desta thread, dona da janela.
    unsafe {
        let owner = CreateWindowExW(WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).ok()?;
        let Ok(menu) = CreatePopupMenu() else {
            let _ = DestroyWindow(owner);
            return None;
        };
        build(menu, items, 0);
        if let Some(d) = default {
            let _ = SetMenuDefaultItem(menu, d, 0);
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        // Sem foco na dona, o menu não some ao clicar fora (padrão documentado do TrackPopupMenu).
        let _ = SetForegroundWindow(owner);
        let r = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0, pt.x, pt.y, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let _ = DestroyWindow(owner);
        let id = r.0 as u32;
        (id != 0).then_some(id)
    }
}
