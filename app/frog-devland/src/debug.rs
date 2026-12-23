//! Depuração visual (só com a feature `debug-shot`; sem ela, tudo aqui é no-op).
//! `DEVLAND_DEBUG_SHOT=<pasta>` (absoluta, local, existente) grava `<passo>-<ilha>.bmp` do renderer de cada
//! ilha, um passo do roteiro de cada módulo (abas, sub-abas, painéis) a cada [`delay`]: vale com a tela
//! bloqueada, onde a captura de tela falha. Com `DEVLAND_FIXTURE=<cenário>`, os módulos mostram dados fixos
//! (o mesmo cenário dá os mesmos pixels), as assinaturas de dados ficam desligadas e o app sai no fim.
use iced::Task;
use iced::window;

/// Espera até a captura: 3 s com dados vivos (a 1ª coleta chegar), 1,2 s com dados fixos (só o layout).
#[cfg(feature = "debug-shot")]
fn delay() -> std::time::Duration {
    if fixture().is_some() { std::time::Duration::from_millis(1200) } else { std::time::Duration::from_secs(3) }
}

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

/// Cenário de dados fixos (`DEVLAND_FIXTURE`, 1–32 de `a-z0-9-`); só vale com a pasta de capturas.
#[cfg(feature = "debug-shot")]
pub fn fixture() -> Option<&'static str> {
    static F: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        shot_dir()?;
        // Só numa instância de teste: dados fixos nunca rodam com as pastas da padrão.
        frog_devland_win::app::instance()?;
        let v = std::env::var("DEVLAND_FIXTURE").ok()?;
        ((1..=32).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).then_some(v)
    })
    .as_deref()
}

/// Ver acima (feature desligada: nunca).
#[cfg(not(feature = "debug-shot"))]
pub fn fixture() -> Option<&'static str> {
    None
}

/// O roteiro de capturas está ligado (há pasta de capturas)?
#[cfg(feature = "debug-shot")]
pub fn active() -> bool {
    shot_dir().is_some()
}

/// Ver acima (feature desligada: nunca).
#[cfg(not(feature = "debug-shot"))]
pub fn active() -> bool {
    false
}

/// Mensagem `msg` após o atraso (só com a pasta de capturas definida), sem ocupar o executor.
#[cfg(feature = "debug-shot")]
pub fn later<M: Send + 'static>(msg: M) -> Task<M> {
    if shot_dir().is_none() {
        return Task::none();
    }
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    let wait = delay();
    let spawned = std::thread::Builder::new().name("devland-shot-timer".into()).stack_size(64 * 1024).spawn(move || {
        std::thread::sleep(wait);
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

/// Respiro entre a última mensagem e a foto: toda mensagem refaz o layout, que recria os editores de texto, e só
/// o redesenho seguinte os põe de volta no renderer. Por isso a foto sai de uma tarefa, não de outra mensagem.
#[cfg(feature = "debug-shot")]
const REDRAW: std::time::Duration = std::time::Duration::from_millis(400);

/// Captura cada janela `(id, ilha)` como `<passo>-<ilha>.bmp` depois de [`REDRAW`] e grava numa thread curta.
#[cfg(feature = "debug-shot")]
pub fn shots<M: Send + 'static>(step: usize, ids: Vec<(window::Id, String)>) -> Task<M> {
    let Some(dir) = shot_dir() else { return Task::none() };
    let all = Task::batch(ids.into_iter().map(move |(w, name)| {
        let path = dir.join(format!("{step:02}-{name}.bmp"));
        // Janela minimizada tem tamanho zero, e a captura do renderer CPU cairia.
        let shot = window::size(w).then(move |s| if s.width >= 1.0 && s.height >= 1.0 { window::screenshot(w) } else { Task::none() });
        shot.then(move |s| {
            let path = path.clone();
            let r = std::thread::Builder::new().name("devland-shot".into()).stack_size(256 * 1024).spawn(move || bmp(&path, &s));
            if let Err(e) = r {
                crate::applog::write("erro", &format!("captura: thread: {e}"));
            }
            Task::none()
        })
    }));
    let (tx, rx) = iced::futures::channel::oneshot::channel::<()>();
    let _ = std::thread::Builder::new().name("devland-shot-timer".into()).stack_size(64 * 1024).spawn(move || {
        std::thread::sleep(REDRAW);
        let _ = tx.send(());
    });
    let mut all = Some(all);
    Task::future(rx).then(move |_| all.take().unwrap_or_else(Task::none))
}

/// Ver acima (feature desligada: nada).
#[cfg(not(feature = "debug-shot"))]
pub fn shots<M: Send + 'static>(_step: usize, _ids: Vec<(window::Id, String)>) -> Task<M> {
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
