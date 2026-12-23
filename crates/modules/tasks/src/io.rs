//! Disco da Task Land (sempre fora da thread de UI): `tasks.json` e imagens em `img\` (PNG + miniatura).
//! Pasta: `<config>\tasks` (`%APPDATA%\<app>\tasks`).
use crate::store::{Store, valid_image_name};
use frog_devland_i18n::{fmt, t};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Teto do `tasks.json` lido.
const MAX_JSON: u64 = 32 * 1024 * 1024;
/// Teto de um PNG lido/aceito (arquivo).
const MAX_PNG: u64 = 32 * 1024 * 1024;
/// Teto de pixels de uma imagem decodificada (recusada antes de alocar).
pub const MAX_PIXELS: u64 = 16_000_000;
/// Imagem da descrição (painel): largura máxima e teto de pixels depois de reduzir.
pub const PAGE_W: u32 = 1600;
const PAGE_PIXELS: u64 = 3_000_000;

fn json_path(dir: &Path) -> PathBuf {
    dir.join("tasks.json")
}

/// Pasta das imagens.
pub fn img_dir(dir: &Path) -> PathBuf {
    dir.join("img")
}

/// Resultado da leitura do store.
pub struct Loaded {
    /// Store (novo se não havia arquivo ou ele era inválido).
    pub store: Store,
    /// Aviso para a UI.
    pub warn: Option<String>,
    /// Pode gravar por cima de `tasks.json` (falso se o arquivo existe mas não deu para ler: nunca
    /// sobrescreve o que não foi lido).
    pub writable: bool,
}

/// Lê o store. Sem arquivo = novo. Inválido ou grande demais = guardado como `tasks.json.bad-<hora>` e
/// começa do zero. Erro de leitura (travado por antivírus/backup) = só leitura nesta execução.
pub fn load(dir: &Path) -> Loaded {
    let p = json_path(dir);
    let fresh = |warn: Option<String>, writable| Loaded { store: Store::new(), warn, writable };
    let read = std::fs::File::open(&p).and_then(|f| {
        let mut s = String::new();
        f.take(MAX_JSON + 1).read_to_string(&mut s).map(|_| s)
    });
    let s = match read {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return fresh(None, true),
        Err(e) => return fresh(Some(fmt(t!("tarefas: não deu para ler tasks.json ({}); nada será gravado até reiniciar", "tasks: couldn't read tasks.json ({}); nothing will be saved until restart"), &[&e])), false),
    };
    let set_aside = |why: String| {
        let bad = dir.join(format!("tasks.json.bad-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())));
        match std::fs::rename(&p, &bad) {
            Ok(()) => fresh(Some(fmt(t!("tarefas: {} (guardado como {})", "tasks: {} (kept as {})"), &[&why, &bad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()])), true),
            Err(_) => fresh(Some(fmt(t!("tarefas: {}; nada será gravado até reiniciar", "tasks: {}; nothing will be saved until restart"), &[&why])), false),
        }
    };
    if s.len() as u64 > MAX_JSON {
        return set_aside(t!("tasks.json grande demais", "tasks.json too large").into());
    }
    match serde_json::from_str::<Store>(&s) {
        Ok(mut st) => match st.fix_ids() {
            Ok(()) => Loaded { store: st, warn: None, writable: true },
            Err(e) => set_aside(e),
        },
        Err(e) => set_aside(fmt(t!("tasks.json inválido: {}", "invalid tasks.json: {}"), &[&e])),
    }
}

/// Grava `json` (tmp + rename).
pub fn save(dir: &Path, json: &str) -> Result<(), String> {
    // Uma por vez: a gravação da saída não disputa o temporário com a de rotina.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let p = json_path(dir);
    let tmp = dir.join(format!("tasks.json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// Nome novo (`<16 hex>.png`), sem colidir com um existente.
fn new_name(dir: &Path) -> String {
    use std::hash::{BuildHasher, Hasher};
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u64(N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let name = format!("{:016x}.png", h.finish());
        if !img_dir(dir).join(&name).exists() {
            return name;
        }
    }
}

/// Redução por média de área para `nw` × `nh` (sem cópia se já é o tamanho). Puro.
fn resize(w: u32, h: u32, px: Vec<u8>, nw: u32, nh: u32) -> (u32, u32, Vec<u8>) {
    if (nw >= w && nh >= h) || w == 0 || h == 0 {
        return (w, h, px);
    }
    let (nw, nh) = (nw.clamp(1, w), nh.clamp(1, h));
    let mut out = vec![0u8; nw as usize * nh as usize * 4];
    for y in 0..nh {
        let (y0, y1) = ((u64::from(y) * u64::from(h) / u64::from(nh)) as u32, (((u64::from(y) + 1) * u64::from(h)).div_ceil(u64::from(nh))) as u32);
        for x in 0..nw {
            let (x0, x1) = ((u64::from(x) * u64::from(w) / u64::from(nw)) as u32, (((u64::from(x) + 1) * u64::from(w)).div_ceil(u64::from(nw))) as u32);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for sy in y0..y1.min(h) {
                for sx in x0..x1.min(w) {
                    let i = (sy as usize * w as usize + sx as usize) * 4;
                    for c in 0..4 {
                        acc[c] += u32::from(px[i + c]);
                    }
                    n += 1;
                }
            }
            let o = (y as usize * nw as usize + x as usize) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    (nw, nh, out)
}

/// Reduz até `max_w` de largura e `max_px` pixels (mantém a proporção; sem cópia se já cabe). Puro.
pub fn shrink(w: u32, h: u32, px: Vec<u8>, max_w: u32, max_px: u64) -> (u32, u32, Vec<u8>) {
    let by_area = if u64::from(w) * u64::from(h) > max_px { ((max_px as f64 * f64::from(w) / f64::from(h.max(1))).sqrt()) as u32 } else { w };
    let nw = w.min(max_w).min(by_area).max(1);
    if nw >= w {
        return (w, h, px);
    }
    let nh = ((u64::from(h) * u64::from(nw)) / u64::from(w)).max(1) as u32;
    resize(w, h, px, nw, nh)
}

fn encode(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    {
        let mut e = png::Encoder::new(&mut buf, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(buf)
}

/// PNG → RGBA (8 bits). Recusa acima de [`MAX_PIXELS`] antes de alocar. Puro.
pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: 80 * 1024 * 1024 });
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().ok()?;
    let (iw, ih) = (r.info().width, r.info().height);
    if iw == 0 || ih == 0 || u64::from(iw) * u64::from(ih) > MAX_PIXELS {
        return None;
    }
    let mut buf = vec![0u8; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    (rgba.len() == w as usize * h as usize * 4).then_some((w, h, rgba))
}

/// Grava uma imagem RGBA como `img\<nome>.png`; devolve o nome.
pub fn store_rgba(dir: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<String, String> {
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(t!("imagem grande demais", "image too large").into());
    }
    let img = img_dir(dir);
    std::fs::create_dir_all(&img).map_err(|e| e.to_string())?;
    let name = new_name(dir);
    write_new(&img.join(&name), &encode(w, h, rgba)?)?;
    Ok(name)
}

/// PNG recebido (MCP): valida decodificando (com teto) e grava os bytes originais.
pub fn store_png(dir: &Path, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() as u64 > MAX_PNG {
        return Err(t!("imagem grande demais", "image too large").into());
    }
    decode(bytes).ok_or(t!("PNG inválido ou acima de 16 Mpx", "invalid PNG or over 16 Mpx"))?;
    let img = img_dir(dir);
    std::fs::create_dir_all(&img).map_err(|e| e.to_string())?;
    let name = new_name(dir);
    write_new(&img.join(&name), bytes)?;
    Ok(name)
}

fn write_new(p: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(p).map_err(|e| e.to_string())?;
    f.write_all(bytes).map_err(|e| e.to_string())
}

/// Pasta das tarefas arquivadas (`<tasks>\arquivadas`).
pub fn archive_dir(dir: &Path) -> PathBuf {
    dir.join(crate::archive::DIR)
}

/// Grava cada arquivada como um `.md` novo (nunca por cima: nome repetido vira `… (2).md`). Um resultado por
/// arquivo, na ordem: quem falhou continua no quadro.
pub fn write_archive(dir: &Path, files: &[crate::archive::Archived]) -> Vec<Result<PathBuf, String>> {
    let out = archive_dir(dir);
    if let Err(e) = std::fs::create_dir_all(&out) {
        return files.iter().map(|_| Err(e.to_string())).collect();
    }
    files
        .iter()
        .map(|a| {
            // Só um nome `.md` solto (sem pasta nem `..`): o nome já vem limpo do `archive`, isto é a 2ª trava.
            let Some(stem) = a.file.strip_suffix(".md").filter(|_| Path::new(&a.file).file_name().is_some_and(|n| n == a.file.as_str())) else {
                return Err(fmt(t!("nome de arquivo inválido: {}", "invalid file name: {}"), &[&a.file]));
            };
            for n in 1..=99 {
                let p = out.join(if n == 1 { a.file.clone() } else { format!("{stem} ({n}).md") });
                let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                    Ok(f) => f,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e.to_string()),
                };
                if let Err(e) = f.write_all(a.text.as_bytes()) {
                    // Criou e falhou ao escrever: não deixa meio arquivo.
                    drop(f);
                    let _ = std::fs::remove_file(&p);
                    return Err(e.to_string());
                }
                return Ok(p);
            }
            Err(fmt(t!("já existem 99 arquivos chamados {}", "99 files named {} already exist"), &[&a.file]))
        })
        .collect()
}

/// Imagem da área de transferência → arquivo. `Ok(None)` = não havia imagem.
pub fn paste(dir: &Path) -> Result<Option<String>, String> {
    let Some(img) = frog_devland_win::clipboard::image() else { return Ok(None) };
    store_rgba(dir, img.width, img.height, &img.pixels).map(Some)
}

/// Nome da miniatura antiga de `name` (capas saíram; só para apagar as que sobraram).
fn thumb_name(name: &str) -> String {
    name.strip_suffix(".png").map_or_else(|| name.to_owned(), |b| format!("{b}.thumb.png"))
}

/// Bytes do PNG (`name` validado; só dentro de `img\`, sem seguir links).
pub fn read_png(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let base = name.strip_suffix(".thumb.png").map(|b| format!("{b}.png"));
    if !valid_image_name(base.as_deref().unwrap_or(name)) {
        return None;
    }
    let p = img_dir(dir).join(name);
    let meta = std::fs::symlink_metadata(&p).ok()?;
    if !meta.is_file() || meta.len() > MAX_PNG {
        return None;
    }
    std::fs::read(p).ok()
}

/// Decodifica `name` para a descrição no painel (≤ [`PAGE_W`] de largura e ~3 Mpx).
pub fn load_rgba(dir: &Path, name: &str) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h, px) = decode(&read_png(dir, name)?)?;
    Some(shrink(w, h, px, PAGE_W, PAGE_PIXELS))
}

/// Apaga as imagens (e miniaturas antigas) `names` — só nomes válidos, só arquivos de `img\`.
pub fn delete_images(dir: &Path, names: &[String]) {
    for n in names.iter().filter(|n| valid_image_name(n)) {
        for f in [n.clone(), thumb_name(n)] {
            let p = img_dir(dir).join(f);
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip_and_shrink() {
        let px: Vec<u8> = (0..4 * 4 * 4).map(|i| i as u8).collect();
        let bytes = encode(4, 4, &px).unwrap();
        assert_eq!(decode(&bytes), Some((4, 4, px.clone())));
        let (w, h, s) = shrink(4, 4, px.clone(), 2, u64::MAX);
        assert_eq!((w, h, s.len()), (2, 2, 16));
        assert_eq!(shrink(4, 4, px.clone(), 8, 4).0, 2, "teto de área");
        assert!(decode(b"lixo").is_none());
    }

    #[test]
    fn files_round_trip() {
        let dir = std::env::temp_dir().join(format!("devland-tasks-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let name = store_rgba(&dir, 2, 2, &[255; 16]).unwrap();
        assert!(valid_image_name(&name));
        assert!(read_png(&dir, "../tasks.json").is_none());
        assert_eq!(load_rgba(&dir, &name).map(|x| (x.0, x.1)), Some((2, 2)));
        delete_images(&dir, std::slice::from_ref(&name));
        assert!(read_png(&dir, &name).is_none());
        save(&dir, &serde_json::to_string(&Store::new()).unwrap()).unwrap();
        let l = load(&dir);
        assert!(l.warn.is_none() && l.writable);
        std::fs::write(dir.join("tasks.json"), "lixo").unwrap();
        let l = load(&dir);
        assert!(l.warn.is_some() && l.writable && !dir.join("tasks.json").exists(), "inválido é guardado, não sobrescrito");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arquivadas_nunca_por_cima() {
        let dir = std::env::temp_dir().join(format!("devland-tasks-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = crate::archive::Archived { id: 1, key: "F-1".into(), file: "F-1 Login.md".into(), text: "# F-1".into() };
        let r = write_archive(&dir, &[a.clone(), a]);
        let names: Vec<String> = r.iter().map(|p| p.as_ref().unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["F-1 Login.md", "F-1 Login (2).md"]);
        assert_eq!(std::fs::read_to_string(archive_dir(&dir).join("F-1 Login.md")).unwrap(), "# F-1");
        for bad in [r"..\fora.md", r"sub\F-1.md", "F-1.txt"] {
            let a = crate::archive::Archived { id: 1, key: "F-1".into(), file: bad.into(), text: String::new() };
            assert!(write_archive(&dir, &[a])[0].is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
