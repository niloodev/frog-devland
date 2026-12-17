//! Vigia (ReadDirectoryChangesW, sem polling): `status.json`, `settings.json`/`.credentials.json`,
//! transcripts e sessões abertas. Rajadas agrupadas (silêncio de 700 ms, no máximo 2 s); cada fonte vira um
//! evento, e os `.jsonl` que mudaram vão junto (a ilha lê só eles).
use notify::{EventKind, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Silêncio que fecha uma rajada (o Claude Code escreve o transcript várias vezes por resposta).
const DEBOUNCE: Duration = Duration::from_millis(700);
/// Teto de uma rajada: com escrita contínua (subagentes), entrega assim mesmo (limites e avisos não atrasam).
const MAX_BURST: Duration = Duration::from_secs(2);
/// Teto de `.jsonl` diferentes numa rajada (acima disso, a ilha varre tudo).
pub const MAX_FILES: usize = 64;

/// O que mudou.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// `status.json` (status line).
    Status,
    /// `~/.claude/settings.json` (status line ligada?).
    Settings,
    /// `~/.claude/.credentials.json` (plano).
    Plan,
    /// Algum `.jsonl` de `~/.claude/projects` (os caminhos vêm em [`Burst::files`]).
    Transcripts,
    /// `~/.claude/sessions` (abertas).
    Live,
}

/// Uma rajada: as fontes e os `.jsonl` que mudaram (vazio com mais de [`MAX_FILES`] = varrer tudo).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Burst {
    pub sources: Vec<Source>,
    pub files: Vec<PathBuf>,
}

/// Pastas vigiadas.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dirs {
    /// `%APPDATA%\frog-devland\claude`.
    pub data: PathBuf,
    /// `~/.claude`.
    pub home: PathBuf,
}

/// Caminhos já montados (sem alocar por evento).
struct Known {
    data: PathBuf,
    home: PathBuf,
    sessions: PathBuf,
    projects: PathBuf,
}

impl Known {
    fn new(d: &Dirs) -> Self {
        Known { data: d.data.clone(), home: d.home.clone(), sessions: d.home.join("sessions"), projects: d.home.join("projects") }
    }
}

fn ext_is(name: &std::ffi::OsStr, ext: &str) -> bool {
    let n = name.as_encoded_bytes();
    n.len() > ext.len() && n[n.len() - ext.len()..].eq_ignore_ascii_case(ext.as_bytes())
}

fn classify(k: &Known, p: &Path) -> Option<Source> {
    let name = p.file_name()?;
    let is = |s: &str| name.as_encoded_bytes().eq_ignore_ascii_case(s.as_bytes());
    if p.parent() == Some(k.data.as_path()) {
        return is(claude_status::FILE).then_some(Source::Status);
    }
    if p.parent() == Some(k.home.as_path()) {
        return if is("settings.json") {
            Some(Source::Settings)
        } else if is(".credentials.json") {
            Some(Source::Plan)
        } else {
            None
        };
    }
    if p.starts_with(&k.sessions) {
        return ext_is(name, ".json").then_some(Source::Live);
    }
    (p.starts_with(&k.projects) && ext_is(name, ".jsonl")).then_some(Source::Transcripts)
}

/// Mantém o vigia vivo; ao dropar, a thread de debounce encerra.
pub struct Handle(#[allow(dead_code)] notify::RecommendedWatcher);

/// Vigia `d` e chama `on` a cada rajada. Pastas ausentes de `~/.claude` são ignoradas (aparecem com o 1º uso
/// do Claude Code e passam a valer no próximo início da ilha); a de dados é criada.
pub fn spawn(d: Dirs, on: impl Fn(Burst) + Send + 'static) -> notify::Result<Handle> {
    let (tx, rx) = mpsc::channel::<(Source, Option<PathBuf>)>();
    let known = Known::new(&d);
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(e) = res else { return };
        if matches!(e.kind, EventKind::Access(_)) {
            return;
        }
        for p in e.paths {
            if let Some(s) = classify(&known, &p) {
                let _ = tx.send((s, (s == Source::Transcripts).then_some(p)));
            }
        }
    })?;
    std::fs::create_dir_all(&d.data).map_err(notify::Error::io)?;
    w.watch(&d.data, RecursiveMode::NonRecursive)?;
    if d.home.is_dir() {
        w.watch(&d.home, RecursiveMode::NonRecursive)?;
        for (sub, mode) in [("projects", RecursiveMode::Recursive), ("sessions", RecursiveMode::NonRecursive)] {
            let p = d.home.join(sub);
            if p.is_dir() {
                w.watch(&p, mode)?;
            }
        }
    }
    std::thread::Builder::new()
        .name("devland-claude-watch".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            // Bloqueia até o 1º evento; junta os seguintes até `DEBOUNCE` de silêncio (no máximo `MAX_BURST`).
            while let Ok(first) = rx.recv() {
                let end = Instant::now() + MAX_BURST;
                let mut b = Burst::default();
                let mut overflow = false;
                let mut add = |(s, p): (Source, Option<PathBuf>), b: &mut Burst| {
                    if !b.sources.contains(&s) {
                        b.sources.push(s);
                    }
                    if let Some(p) = p
                        && !b.files.contains(&p)
                    {
                        if b.files.len() < MAX_FILES { b.files.push(p) } else { overflow = true }
                    }
                };
                add(first, &mut b);
                loop {
                    let left = end.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    match rx.recv_timeout(DEBOUNCE.min(left)) {
                        Ok(x) => add(x, &mut b),
                        Err(_) => break,
                    }
                }
                if overflow {
                    b.files.clear();
                }
                on(b);
            }
        })
        .map_err(notify::Error::io)?;
    Ok(Handle(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_paths() {
        let k = Known::new(&Dirs { data: PathBuf::from(r"C:\ad\frog-devland\claude"), home: PathBuf::from(r"C:\u\.claude") });
        let c = |p: &str| classify(&k, Path::new(p));
        assert_eq!(c(r"C:\ad\frog-devland\claude\status.json"), Some(Source::Status));
        assert_eq!(c(r"C:\ad\frog-devland\claude\status.123.tmp"), None);
        assert_eq!(c(r"C:\u\.claude\settings.json"), Some(Source::Settings));
        assert_eq!(c(r"C:\u\.claude\Settings.JSON"), Some(Source::Settings));
        assert_eq!(c(r"C:\u\.claude\.credentials.json"), Some(Source::Plan));
        assert_eq!(c(r"C:\u\.claude\history.jsonl"), None);
        assert_eq!(c(r"C:\u\.claude\projects\p\s.jsonl"), Some(Source::Transcripts));
        assert_eq!(c(r"C:\u\.claude\projects\p\s\subagents\a.jsonl"), Some(Source::Transcripts));
        assert_eq!(c(r"C:\u\.claude\sessions\14980.json"), Some(Source::Live));
        assert_eq!(c(r"C:\u\.claude\sessions\14980.abc.key"), None);
    }
}
