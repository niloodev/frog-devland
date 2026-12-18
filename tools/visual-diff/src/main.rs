//! Regressão visual (ferramenta de dev, fora do app): compara as capturas `*.bmp` de `<atual>` com as de
//! `<base>` (mesmo nome, mesma pasta relativa), grava a diferença em `<saída>` e um `report.html` lado a lado.
//! Uso: `visual-diff <base> <atual> <saída>`. Sai com 1 se algo mudou, faltou ou sobrou.
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Diferença por canal abaixo disto não conta (antialiasing).
const TOLERANCE: u8 = 8;

/// Imagem RGBA decodificada do BMP 32 bits de cima para baixo que o `debug-shot` grava.
struct Image {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

fn read_bmp(p: &Path) -> Result<Image, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let u32_at = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let i32_at = |i: usize| b.get(i..i + 4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    if b.get(..2) != Some(b"BM") {
        return Err(format!("{}: não é BMP", p.display()));
    }
    let (Some(off), Some(w), Some(h)) = (u32_at(10), i32_at(18), i32_at(22)) else { return Err(format!("{}: cabeçalho curto", p.display())) };
    let (w, top_down) = (w.unsigned_abs() as usize, h < 0);
    let h = h.unsigned_abs() as usize;
    // Mesmo teto do `debug-shot` ao gravar: cabeçalho estranho não vira alocação gigante.
    if w == 0 || h == 0 || w > 16_384 || h > 16_384 {
        return Err(format!("{}: tamanho inválido {w}x{h}", p.display()));
    }
    let data = b.get(off as usize..off as usize + w * h * 4).ok_or_else(|| format!("{}: dados curtos", p.display()))?;
    let mut px = vec![[0u8; 4]; w * h];
    for y in 0..h {
        let src = if top_down { y } else { h - 1 - y };
        for x in 0..w {
            let i = (src * w + x) * 4;
            px[y * w + x] = [data[i + 2], data[i + 1], data[i], data[i + 3]];
        }
    }
    Ok(Image { w, h, px })
}

fn write_bmp(p: &Path, img: &Image) -> std::io::Result<()> {
    let data = (img.w * img.h * 4) as u32;
    let mut out = Vec::with_capacity(54 + data as usize);
    out.extend_from_slice(b"BM");
    for v in [54 + data, 0, 54, 40] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(img.w as i32).to_le_bytes());
    out.extend_from_slice(&(-(img.h as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for p in &img.px {
        out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
    }
    std::fs::write(p, out)
}

/// Pixels diferentes (acima da tolerância) e a imagem da diferença: atual apagada, mudança em vermelho.
fn diff(a: &Image, b: &Image) -> (usize, Image) {
    let mut n = 0;
    let px = a
        .px
        .iter()
        .zip(&b.px)
        .map(|(x, y)| {
            let changed = x.iter().zip(y).take(3).any(|(p, q)| p.abs_diff(*q) > TOLERANCE);
            if changed {
                n += 1;
                [255, 0, 64, 255]
            } else {
                let g = ((u16::from(y[0]) + u16::from(y[1]) + u16::from(y[2])) / 3 / 3) as u8 + 170;
                [g, g, g, 255]
            }
        })
        .collect();
    (n, Image { w: b.w, h: b.h, px })
}

/// Todos os `.bmp` sob `root`, com o caminho relativo.
fn bmps(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("bmp")) {
                out.extend(p.strip_prefix(root).ok().map(Path::to_path_buf));
            }
        }
    }
    out.sort();
    out
}

fn uri(p: &Path) -> String {
    format!("file:///{}", p.display().to_string().replace('\\', "/"))
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [base, now, out] = args.as_slice() else {
        eprintln!("uso: visual-diff <base> <atual> <saída>");
        std::process::exit(2);
    };
    let _ = std::fs::create_dir_all(out);
    let (old, new) = (bmps(base), bmps(now));
    let mut rows = String::new();
    let mut problems = 0;
    let mut same = 0;
    for rel in old.iter().chain(new.iter().filter(|r| !old.contains(r))) {
        let (b, n) = (base.join(rel), now.join(rel));
        let status = match (b.is_file(), n.is_file()) {
            (true, false) => "faltou na atual".to_owned(),
            (false, true) => "nova (sem base)".to_owned(),
            _ => match (read_bmp(&b), read_bmp(&n)) {
                (Ok(x), Ok(y)) if (x.w, x.h) != (y.w, y.h) => format!("tamanho mudou: {}×{} → {}×{}", x.w, x.h, y.w, y.h),
                (Ok(x), Ok(y)) => {
                    let (count, img) = diff(&x, &y);
                    if count == 0 {
                        same += 1;
                        continue;
                    }
                    let d = out.join(rel.to_string_lossy().replace(['\\', '/'], "_"));
                    let _ = write_bmp(&d, &img);
                    let _ = write!(rows, "<tr><td colspan=3><b>{}</b>: {count} px diferentes</td></tr><tr><td><img src=\"{}\"></td><td><img src=\"{}\"></td><td><img src=\"{}\"></td></tr>", rel.display(), uri(&b), uri(&n), uri(&d));
                    problems += 1;
                    continue;
                }
                (Err(e), _) | (_, Err(e)) => e,
            },
        };
        problems += 1;
        let _ = write!(rows, "<tr><td colspan=3><b>{}</b>: {status}</td></tr>", rel.display());
    }
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>visual-check</title><style>body{{font:14px Segoe UI;background:#222;color:#eee}}img{{max-width:32vw}}td{{vertical-align:top;padding:4px}}</style>\
         <h1>visual-check: {problems} com diferença, {same} iguais</h1><p>base | atual | diferença (vermelho)</p><table>{rows}</table>"
    );
    let report = out.join("report.html");
    let _ = std::fs::write(&report, html);
    println!("visual-check: {problems} com diferença, {same} iguais; relatório: {}", report.display());
    std::process::exit(i32::from(problems > 0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bmp_roundtrip_and_diff() {
        let img = Image { w: 2, h: 1, px: vec![[10, 20, 30, 255], [200, 100, 50, 255]] };
        let p = std::env::temp_dir().join(format!("vdiff-{}.bmp", std::process::id()));
        write_bmp(&p, &img).unwrap();
        let back = read_bmp(&p).unwrap();
        assert_eq!(back.px, img.px);
        let mut other = Image { w: 2, h: 1, px: img.px.clone() };
        other.px[1][0] = 150;
        other.px[0][0] = 13; // dentro da tolerância
        assert_eq!(diff(&img, &other).0, 1);
        let _ = std::fs::remove_file(p);
    }
}
