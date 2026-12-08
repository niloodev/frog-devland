//! Hot-reload: `notify` (ReadDirectoryChangesW) → debounce → callback. Sem polling.
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use notify::{EventKind, RecursiveMode, Watcher};

/// Janela de debounce: editores salvam em várias escritas.
pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// Mantém o watcher vivo; ao dropar, a thread de debounce encerra.
pub struct WatchHandle(#[allow(dead_code)] notify::RecommendedWatcher);

fn relevant(ev: &notify::Event) -> bool {
    !matches!(ev.kind, EventKind::Access(_))
        && ev.paths.iter().any(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("config.toml") || n.eq_ignore_ascii_case("theme.toml"))
        })
}

/// Observa `dir` (não recursivo) e chama `on_change` após cada rajada de mudanças.
pub fn spawn(dir: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<WatchHandle> {
    let (tx, rx) = mpsc::channel::<()>();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok_and(|e| relevant(&e)) {
            let _ = tx.send(());
        }
    })?;
    w.watch(dir, RecursiveMode::NonRecursive)?;
    std::thread::Builder::new()
        .name("devland-watch".into())
        .stack_size(1024 * 1024) // parse de TOML aninhado roda aqui
        .spawn(move || {
            // Bloqueia até o 1º evento; agrupa os seguintes até `DEBOUNCE` de silêncio.
            while rx.recv().is_ok() {
                while rx.recv_timeout(DEBOUNCE).is_ok() {}
                on_change();
            }
        })
        .map_err(notify::Error::io)?;
    Ok(WatchHandle(w))
}
