//! Log mínimo em `%LOCALAPPDATA%\frog-devland\frog-devland.log` (≤ 256 KiB). `write` só enfileira:
//! a escrita roda na thread `devland-log`, nunca na de UI.
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{SyncSender, sync_channel};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_LINE: usize = 2048;
static TX: OnceLock<Option<SyncSender<String>>> = OnceLock::new();

fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("frog-devland").join("frog-devland.log"))
}

fn append(p: &PathBuf, line: &str) {
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let truncate = std::fs::metadata(p).is_ok_and(|m| m.len() > MAX_BYTES);
    let f = std::fs::OpenOptions::new().create(true).append(!truncate).write(true).truncate(truncate).open(p);
    if let Ok(mut f) = f {
        let _ = writeln!(f, "{line}");
    }
}

fn sender() -> Option<&'static SyncSender<String>> {
    TX.get_or_init(|| {
        let p = path()?;
        let (tx, rx) = sync_channel::<String>(64);
        std::thread::Builder::new()
            .name("devland-log".into())
            .stack_size(64 * 1024)
            .spawn(move || rx.iter().for_each(|l| append(&p, &l)))
            .ok()?;
        Some(tx)
    })
    .as_ref()
}

/// Linha pronta: `<unix> nível: mensagem` numa linha só (erros do TOML vêm multilinha), com teto.
fn line(level: &str, msg: &str) -> String {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut one = msg.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((i, _)) = one.char_indices().nth(MAX_LINE) {
        one.truncate(i);
        one.push_str(" …");
    }
    format!("{ts} {level}: {one}")
}

/// Enfileira uma linha (`nível: mensagem`); fila cheia (64) descarta. Uma entrada por linha.
pub fn write(level: &str, msg: &str) {
    eprintln!("[frog-devland] {level}: {msg}");
    if let Some(tx) = sender() {
        let _ = tx.try_send(line(level, msg));
    }
}

/// Grava já, na thread atual. Só no início do `main`, antes da UI: uma saída logo depois (outra instância,
/// sem pasta) perderia a linha enfileirada em [`write`], já que o processo acaba antes da thread do log.
pub fn write_now(level: &str, msg: &str) {
    eprintln!("[frog-devland] {level}: {msg}");
    if let Some(p) = path() {
        append(&p, &line(level, msg));
    }
}
