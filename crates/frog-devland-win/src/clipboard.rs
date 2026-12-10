//! Imagem da área de transferência (`CF_DIB`: prints, "copiar imagem" dos navegadores) → RGBA.
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_DIB;

/// Teto de lado (px) e de bytes aceitos.
const MAX_SIDE: u32 = 4096;

/// Imagem RGBA (8 bits por canal, linhas de cima para baixo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    /// Largura.
    pub width: u32,
    /// Altura.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub pixels: Vec<u8>,
}

/// Há imagem na área de transferência (sem abrir).
pub fn has_image() -> bool {
    // SAFETY: consulta pura.
    unsafe { IsClipboardFormatAvailable(u32::from(CF_DIB.0)).is_ok() }
}

/// Lê a imagem (`None`: sem imagem, formato não suportado ou maior que 4096²). Chamar fora da UI.
pub fn image() -> Option<Rgba> {
    // Outro programa pode estar com a área aberta: tenta algumas vezes.
    let mut opened = false;
    for _ in 0..5 {
        // SAFETY: sem dona (None): a área fica com esta thread até o `CloseClipboard` abaixo.
        if unsafe { OpenClipboard(None) }.is_ok() {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if !opened {
        return None;
    }
    let out = read_dib();
    // SAFETY: aberta acima nesta thread.
    let _ = unsafe { CloseClipboard() };
    out
}

fn read_dib() -> Option<Rgba> {
    // SAFETY: área aberta por esta thread (`image`); o handle é do sistema e só é lido entre
    // `GlobalLock`/`GlobalUnlock`, dentro de `GlobalSize` bytes; nada é guardado depois.
    unsafe {
        let h: HANDLE = GetClipboardData(u32::from(CF_DIB.0)).ok()?;
        let g = HGLOBAL(h.0);
        let size = GlobalSize(g);
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(p, size);
        let r = decode_dib(bytes);
        let _ = GlobalUnlock(g);
        r
    }
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}

/// DIB empacotado (cabeçalho + [máscaras] + pixels) → RGBA. 24 e 32 bits, `BI_RGB`/`BI_BITFIELDS`. Puro.
pub fn decode_dib(b: &[u8]) -> Option<Rgba> {
    let hsize = u32_at(b, 0)? as usize;
    if !(40..=124).contains(&hsize) {
        return None;
    }
    let w = i32::from_le_bytes(b.get(4..8)?.try_into().ok()?);
    let h = i32::from_le_bytes(b.get(8..12)?.try_into().ok()?);
    let bpp = u16_at(b, 14)?;
    let comp = u32_at(b, 16)?;
    let (width, height) = (w.unsigned_abs(), h.unsigned_abs());
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE || !matches!(bpp, 24 | 32) {
        return None;
    }
    // BI_RGB (0) ou BI_BITFIELDS (3; no cabeçalho de 40 bytes as 3 máscaras vêm depois dele).
    let masks_after = comp == 3 && hsize == 40;
    if comp != 0 && comp != 3 {
        return None;
    }
    let colors = u32_at(b, 32).unwrap_or(0) as usize;
    let off = hsize + if masks_after { 12 } else { 0 } + if bpp <= 8 { colors * 4 } else { 0 };
    let stride = (width as usize * usize::from(bpp)).div_ceil(32) * 4;
    let need = off.checked_add(stride.checked_mul(height as usize)?)?;
    if b.len() < need {
        return None;
    }
    let mut px = vec![0u8; width as usize * height as usize * 4];
    let mut any_alpha = false;
    for y in 0..height as usize {
        // Altura positiva = de baixo para cima.
        let src_row = if h > 0 { height as usize - 1 - y } else { y };
        let row = &b[off + src_row * stride..];
        for x in 0..width as usize {
            let (bl, g, r, a) = if bpp == 32 {
                let s = &row[x * 4..x * 4 + 4];
                (s[0], s[1], s[2], s[3])
            } else {
                let s = &row[x * 3..x * 3 + 3];
                (s[0], s[1], s[2], 255)
            };
            any_alpha |= a != 0;
            let d = &mut px[(y * width as usize + x) * 4..][..4];
            d.copy_from_slice(&[r, g, bl, a]);
        }
    }
    // 32 bits com alfa todo zero = BGRX (sem alfa): opaco.
    if bpp == 32 && !any_alpha {
        for a in px.iter_mut().skip(3).step_by(4) {
            *a = 255;
        }
    }
    Some(Rgba { width, height, pixels: px })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_bottom_up_bgrx() {
        // 2×1, 32 bits, BI_RGB, alfa zero.
        let mut b = vec![0u8; 40];
        b[0] = 40;
        b[4..8].copy_from_slice(&2i32.to_le_bytes());
        b[8..12].copy_from_slice(&1i32.to_le_bytes());
        b[12] = 1;
        b[14] = 32;
        b.extend_from_slice(&[1, 2, 3, 0, 4, 5, 6, 0]);
        let r = decode_dib(&b).unwrap();
        assert_eq!((r.width, r.height), (2, 1));
        assert_eq!(r.pixels, vec![3, 2, 1, 255, 6, 5, 4, 255]);
        assert!(decode_dib(&b[..44]).is_none(), "curto demais");
    }
}
