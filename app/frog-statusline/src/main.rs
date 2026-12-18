//! Status line do Claude Code para a Claude Land: lê o JSON do stdin, grava o que importa em
//! `%APPDATA%\<app>\claude\status.json` (`<app>` segue o `--instance`; tmp + rename) e imprime uma linha curta.
//! Nunca falha alto: qualquer erro só deixa de gravar (a linha do Claude Code não pode quebrar).
use std::io::{Read, Write};

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn main() {
    let mut buf = Vec::new();
    let _ = std::io::stdin().lock().take(claude_status::MAX_BYTES as u64 + 1).read_to_end(&mut buf);
    let t = now();
    let Ok(s) = std::str::from_utf8(&buf).map_err(|_| ()).and_then(|j| claude_status::from_statusline(j, t).map_err(|_| ())) else { return };
    // `--instance <nome>` (posto pelo app na instância de teste): grava na pasta dela. Inválido = não grava.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let inst = frog_devland_win::app::instance_arg(&args).ok().map(|n| frog_devland_win::app::set_instance(n.as_deref()));
    let dir = if matches!(inst, Some(Ok(()))) { frog_devland_win::app::roaming_dir().map(|d| d.join("claude")) } else { None };
    let s = match &dir {
        Some(d) => save(d, s, t),
        None => s,
    };
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", claude_status::line(&s, t));
}

/// Junta com o anterior e grava; devolve o que foi gravado (ou o novo, se não deu).
fn save(dir: &std::path::Path, s: claude_status::Status, t: i64) -> claude_status::Status {
    let path = dir.join(claude_status::FILE);
    let old = std::fs::read_to_string(&path).ok().and_then(|j| claude_status::parse(&j));
    let s = claude_status::merge(s, old.as_ref(), t);
    let Some(json) = claude_status::to_json(&s) else { return s };
    if std::fs::create_dir_all(dir).is_ok() {
        // Um tmp por processo: várias sessões podem escrever ao mesmo tempo; o rename é atômico.
        let tmp = dir.join(format!("status.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    s
}
