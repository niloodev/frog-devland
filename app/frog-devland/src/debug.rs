//! Depuração visual (só com a feature `debug-shot`; sem ela, tudo aqui é no-op).
//! `DEVLAND_DEBUG_SHOT=<pasta>` (absoluta, local, existente) grava `shot-<aba>-<i>.bmp` do renderer de cada
//! ilha, uma rodada por aba da Dev a cada [`DELAY`] — vale com a tela bloqueada, onde captura de tela falha.
use iced::Task;
use iced::window;

/// Espera até a captura (dados da 1ª coleta já chegaram).
#[cfg(feature = "debug-shot")]
const DELAY: std::time::Duration = std::time::Duration::from_secs(3);

/// Pasta das capturas: absoluta, sem UNC e já existente (lida uma vez).
#[cfg(feature = "debug-shot")]
fn shot_dir() -> Option<&'static std::path::Path> {
    static DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        use std::path::{Component, Prefix};
        let p = std::path::PathBuf::from(std::env::var_os("DEVLAND_DEBUG_SHOT")?);
        let unc = matches!(p.components().next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..)));
        (p.is_absolute() && !unc && p.is_dir()).then_some(p)
    })
    .as_deref()
}

/// Mensagem `msg` após [`DELAY`] (só com a pasta de capturas definida), sem ocupar o executor.
#[cfg(feature = "debug-shot")]
pub fn later<M: Send + 'static>(msg: M) -> Task<M> {
    if shot_dir().is_none() {
        return Task::none();
    }
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new().name("devland-shot-timer".into()).stack_size(64 * 1024).spawn(move || {
        std::thread::sleep(DELAY);
        let _ = tx.send(msg);
    });
    if spawned.is_err() {
        return Task::none();
    }
    Task::future(rx).then(|r| r.map_or_else(|_| Task::none(), Task::done))
}

/// Ver acima (feature desligada: nada).
#[cfg(not(feature = "debug-shot"))]
pub fn later<M: Send + 'static>(_msg: M) -> Task<M> {
    Task::none()
}

/// Captura cada janela de `ids` (na ordem) como `shot-<tag>-<i>.bmp` e grava numa thread curta.
#[cfg(feature = "debug-shot")]
pub fn shots<M: Send + 'static>(tag: usize, ids: Vec<window::Id>) -> Task<M> {
    let Some(dir) = shot_dir() else { return Task::none() };
    Task::batch(ids.into_iter().enumerate().map(move |(i, w)| {
        let path = dir.join(format!("shot-{tag}-{i}.bmp"));
        window::screenshot(w).then(move |s| {
            let path = path.clone();
            let r = std::thread::Builder::new().name("devland-shot".into()).stack_size(256 * 1024).spawn(move || bmp(&path, &s));
            if let Err(e) = r {
                crate::applog::write("erro", &format!("captura: thread: {e}"));
            }
            Task::none()
        })
    }))
}

/// Ver acima (feature desligada: nada).
#[cfg(not(feature = "debug-shot"))]
pub fn shots<M: Send + 'static>(_tag: usize, _ids: Vec<window::Id>) -> Task<M> {
    Task::none()
}

/// BMP 32 bits de cima para baixo. Dimensões limitadas (≤ 16384 por lado) e conferidas com os bytes.
#[cfg(feature = "debug-shot")]
fn bmp(path: &std::path::Path, s: &window::Screenshot) {
    const MAX_SIDE: u32 = 16_384;
    let (w, h) = (s.size.width, s.size.height);
    if w > MAX_SIDE || h > MAX_SIDE || s.rgba.len() != w as usize * h as usize * 4 {
        crate::applog::write("erro", &format!("captura {}: tamanho inválido {w}x{h}", path.display()));
        return;
    }
    let data = w * h * 4; // ≤ 2^30: cabe em u32
    let (wi, hi) = (w as i32, h as i32); // ≤ 16384: cabe em i32
    let mut out = Vec::with_capacity(54 + data as usize);
    out.extend_from_slice(b"BM");
    for v in [54 + data, 0, 54, 40] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&wi.to_le_bytes());
    out.extend_from_slice(&(-hi).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for px in s.rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    if let Err(e) = std::fs::write(path, out) {
        crate::applog::write("erro", &format!("captura {}: {e}", path.display()));
    }
}
