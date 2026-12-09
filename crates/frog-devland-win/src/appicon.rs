//! Ícones de programas e janelas em RGBA (para `iced::widget::image`): do `.exe` (`SHDefExtractIconW`) ou
//! da janela (`WM_GETICON`/ícone da classe). Bloqueia (I/O, mensagem a outro processo): fora da UI.
use crate::RawHwnd;
use std::path::Path;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW, GetIconInfo, HICON, ICON_BIG, ICON_SMALL2, ICONINFO, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_GETICON,
};
use windows::core::HSTRING;

/// Lado máximo aceito (px).
const MAX_SIDE: i32 = 256;
/// Prazo para a janela responder ao `WM_GETICON` (travada não segura a thread).
const GETICON_MS: u32 = 100;

/// Imagem RGBA (não pré-multiplicada), `w × h × 4` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    /// Largura (px).
    pub w: u32,
    /// Altura (px).
    pub h: u32,
    /// Pixels RGBA.
    pub px: Vec<u8>,
}

/// BGRA (GDI, 32 bpp) → RGBA. Sem alfa nenhum (ícone antigo): usa a máscara (`mask` BGRA, branco =
/// transparente) ou opaco. Puro.
pub fn bgra_to_rgba(mut px: Vec<u8>, mask: Option<&[u8]>) -> Vec<u8> {
    let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        p.swap(0, 2);
        if !has_alpha {
            let transparent = mask.and_then(|m| m.get(i * 4)).is_some_and(|&b| b != 0);
            p[3] = if transparent { 0 } else { 255 };
        }
    }
    px
}

/// Pixels BGRA de cima para baixo do bitmap `bmp` (`w × h`).
fn dib(bmp: HBITMAP, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    // SAFETY: DC de memória nosso, apagado no fim; `buf` tem `w × h × 4` bytes para 32 bpp de cima
    // para baixo (`biHeight` negativo), exatamente o que `GetDIBits` escreve.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let n = GetDIBits(dc, bmp, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (n == h).then_some(buf)
    }
}

/// HICON (não destruído aqui) → RGBA.
fn from_hicon(icon: HICON) -> Option<Rgba> {
    let mut ii = ICONINFO::default();
    // SAFETY: `ii` local; os dois bitmaps devolvidos são nossos e apagados abaixo em todos os caminhos.
    unsafe { GetIconInfo(icon, &mut ii) }.ok()?;
    let (color, mask) = (ii.hbmColor, ii.hbmMask);
    let out = (|| {
        if color.is_invalid() {
            return None; // monocromático: raro, fica o glifo genérico
        }
        let mut bm = BITMAP::default();
        // SAFETY: bitmap vivo; `bm` local com o tamanho informado.
        if unsafe { GetObjectW(HGDIOBJ(color.0), size_of::<BITMAP>() as i32, Some((&raw mut bm).cast())) } == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
            return None;
        }
        let px = dib(color, w, h)?;
        let m = if mask.is_invalid() { None } else { dib(mask, w, h) };
        Some(Rgba { w: w as u32, h: h as u32, px: bgra_to_rgba(px, m.as_deref()) })
    })();
    // SAFETY: bitmaps criados pelo `GetIconInfo` acima (donos: nós).
    unsafe {
        if !color.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(color.0));
        }
        if !mask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(mask.0));
        }
    }
    out
}

/// Ícone principal do `.exe` em `px` px. `None` sem ícone.
pub fn exe_icon(path: &Path, px: u32) -> Option<Rgba> {
    // Só `.exe` local: caminho de rede faria o Windows ir ao servidor SMB (hash NTLM, travar a thread).
    if !crate::launch::path_ok(path) {
        return None;
    }
    let p = HSTRING::from(path.as_os_str());
    let mut icon = HICON::default();
    // SAFETY: caminho vivo durante a chamada; o HICON devolvido é nosso e destruído logo após a cópia.
    unsafe {
        SHDefExtractIconW(&p, 0, 0, Some(&mut icon), None, px.clamp(16, MAX_SIDE as u32)).ok().ok()?;
        if icon.is_invalid() {
            return None;
        }
        let r = from_hicon(icon);
        let _ = DestroyIcon(icon);
        r
    }
}

/// Ícone que a janela mostra na barra (`WM_GETICON`, senão o da classe). `px` > 20 prefere o grande.
/// Só se a janela ainda for do processo `wpid`. O HICON é da janela: não é destruído.
pub fn window_icon(raw: RawHwnd, wpid: u32, px: u32) -> Option<Rgba> {
    let h: HWND = crate::apps::valid(raw, wpid)?;
    let kinds = if px > 20 { [ICON_BIG, ICON_SMALL2] } else { [ICON_SMALL2, ICON_BIG] };
    for k in kinds {
        let mut r = 0usize;
        // SAFETY: só envia uma consulta com prazo (janela travada não prende a thread); `r` local.
        let ok = unsafe { SendMessageTimeoutW(h, WM_GETICON, WPARAM(k as usize), LPARAM(0), SMTO_ABORTIFHUNG, GETICON_MS, Some(&mut r)) };
        if ok.0 != 0 && r != 0
            && let Some(i) = from_hicon(HICON(r as *mut core::ffi::c_void))
        {
            return Some(i);
        }
    }
    for idx in if px > 20 { [GCLP_HICON, GCLP_HICONSM] } else { [GCLP_HICONSM, GCLP_HICON] } {
        // SAFETY: consulta pura (janela morta → 0).
        let v = unsafe { GetClassLongPtrW(h, idx) };
        if v != 0
            && let Some(i) = from_hicon(HICON(v as *mut core::ffi::c_void))
        {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_and_keeps_alpha() {
        let v = bgra_to_rgba(vec![1, 2, 3, 128, 4, 5, 6, 0], None);
        assert_eq!(v, vec![3, 2, 1, 128, 6, 5, 4, 0]);
    }

    #[test]
    fn no_alpha_uses_mask() {
        // Sem alfa: máscara branca = transparente, preta = opaco.
        let mask = [255, 255, 255, 0, 0, 0, 0, 0];
        let v = bgra_to_rgba(vec![1, 2, 3, 0, 4, 5, 6, 0], Some(&mask));
        assert_eq!(v, vec![3, 2, 1, 0, 6, 5, 4, 255]);
        assert_eq!(bgra_to_rgba(vec![1, 2, 3, 0], None)[3], 255, "sem máscara: opaco");
    }

    #[test]
    fn live_own_exe_icon_or_none() {
        // O executável de teste pode não ter ícone; o do sistema tem.
        let notepad = crate::system::windows_dir().map(|d| d.join("notepad.exe"));
        if let Some(i) = notepad.filter(|p| p.exists()).and_then(|p| exe_icon(&p, 32)) {
            assert_eq!(i.px.len(), (i.w * i.h * 4) as usize);
        }
    }
}
