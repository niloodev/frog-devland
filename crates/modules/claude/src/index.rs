//! Índice incremental dos transcripts do Claude Code (`~/.claude/projects/**/*.jsonl`): tokens por dia e
//! projeto e as sessões recentes. Formato interno do Claude Code: linha estranha é ignorada, nunca erro.
//! Só bytes novos são lidos (offset por arquivo); o índice fica em `%LOCALAPPDATA%\frog-devland\claude`.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{BufRead, Read, Seek};
use std::path::{Path, PathBuf};

/// Versão do `index.json` (outra = reconstrói).
const VERSION: u32 = 2;
/// Dias guardados.
pub const KEEP_DAYS: i64 = 60;
/// Sessões guardadas.
const KEEP_SESSIONS: usize = 60;
/// Ids recentes por arquivo, em hash (o Claude Code repete a mesma mensagem em linhas seguidas).
const RECENT_IDS: usize = 4;
/// Teto de uma linha lida (respostas enormes são puladas sem guardar na memória).
const MAX_LINE: usize = 8 * 1024 * 1024;
/// Teto do `index.json`.
const MAX_INDEX: u64 = 16 * 1024 * 1024;

/// Dia local `AAAA-MM-DD` (ordena como texto).
pub type Day = String;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileState {
    /// Bytes já lidos (sempre no fim de uma linha completa).
    len: u64,
    #[serde(default)]
    recent: VecDeque<u64>,
    /// Transcript do Claude Code do WSL.
    #[serde(default)]
    wsl: bool,
}

/// Uma sessão do Claude Code.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    /// Pasta em que rodou.
    pub cwd: String,
    /// Título gerado pelo Claude Code (`ai-title`), se houver.
    pub title: String,
    /// Modelo da última resposta ("Opus 5.5").
    pub model: String,
    /// Última resposta (Unix, s).
    pub last: i64,
    /// Sessão do Claude Code do WSL.
    #[serde(default)]
    pub wsl: bool,
}

/// O índice persistido.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    v: u32,
    files: HashMap<String, FileState>,
    /// Dia → projeto → tokens (entrada + saída + gravação de cache).
    pub days: BTreeMap<Day, BTreeMap<String, u64>>,
    /// Sessões por id (as recentes e as fixadas).
    pub sessions: HashMap<String, Session>,
    /// Ids que a poda nunca tira (sessões fixadas; vêm do `pins.json`, não são gravados aqui).
    #[serde(skip)]
    pub keep: std::collections::HashSet<String>,
}

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    cwd: String,
    #[serde(rename = "sessionId", default)]
    session_id: String,
    #[serde(rename = "aiTitle", default)]
    ai_title: String,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: String,
    #[serde(default)]
    model: String,
    usage: Option<Usage>,
}

#[derive(Deserialize, Default)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
}

/// `2026-12-17T14:22:05.123Z` → Unix (s). Só UTC (`Z`), como o Claude Code grava.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || !s.ends_with('Z') {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Dias desde 1970-01-01 (algoritmo de Howard Hinnant).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `claude-opus-5-5` → `Opus 5.5`; `claude-sonnet-4-5-20250929` → `Sonnet 4.5`. Outros ficam como estão.
pub fn model_name(id: &str) -> String {
    let Some(rest) = id.strip_prefix("claude-") else { return id.chars().take(32).collect() };
    let mut parts = rest.split('-').filter(|p| !(p.len() == 8 && p.bytes().all(|b| b.is_ascii_digit())));
    let Some(family) = parts.next() else { return String::new() };
    let mut name: String = family.chars().take(1).flat_map(char::to_uppercase).chain(family.chars().skip(1)).collect();
    let version: Vec<&str> = parts.filter(|p| p.bytes().all(|b| b.is_ascii_digit())).collect();
    if !version.is_empty() {
        name.push(' ');
        name.push_str(&version.join("."));
    }
    name.chars().take(32).collect()
}

/// Nome do projeto: última pasta do `cwd`.
pub fn project_of(cwd: &str) -> String {
    let p = cwd.trim_end_matches(['\\', '/']);
    p.rsplit(['\\', '/']).next().unwrap_or(p).chars().filter(|c| !c.is_control()).take(64).collect()
}

/// FNV-1a de 64 bits (estável entre versões do Rust: o hash fica gravado no índice).
fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, &x| (h ^ x as u64).wrapping_mul(0x0100_0000_01b3))
}

impl Index {
    fn fresh() -> Self {
        Index { v: VERSION, ..Index::default() }
    }

    /// Processa uma linha do transcript. `local_day` converte Unix → dia local.
    fn line(&mut self, raw: &[u8], st: &mut FileState, local_day: &mut impl FnMut(i64) -> Option<Day>) {
        // Filtro barato antes do parse (SIMD): só respostas e títulos interessam.
        let has = |pat: &[u8]| memchr::memmem::find(raw, pat).is_some();
        if !has(br#""type":"assistant""#) && !has(br#""type":"ai-title""#) {
            return;
        }
        let Ok(l) = serde_json::from_slice::<Line>(raw) else { return };
        if l.kind == "ai-title" {
            if !l.session_id.is_empty() && !l.ai_title.is_empty() {
                let s = self.sessions.entry(l.session_id.clone()).or_insert_with(|| Session { id: l.session_id.clone(), ..Session::default() });
                s.wsl = st.wsl;
                s.title = l.ai_title.chars().filter(|c| !c.is_control()).take(120).collect();
            }
            return;
        }
        if l.kind != "assistant" {
            return;
        }
        let (Some(msg), Some(ts)) = (l.message, parse_ts(&l.timestamp)) else { return };
        // Mesma mensagem repetida (uma linha por bloco do conteúdo): conta uma vez.
        if !msg.id.is_empty() {
            let h = fnv(msg.id.as_bytes());
            if st.recent.contains(&h) {
                return;
            }
            st.recent.push_back(h);
            if st.recent.len() > RECENT_IDS {
                st.recent.pop_front();
            }
        }
        if let Some(u) = msg.usage {
            let tokens = u.input_tokens.saturating_add(u.output_tokens).saturating_add(u.cache_creation_input_tokens);
            if tokens > 0
                && let Some(day) = local_day(ts)
            {
                let e = self.days.entry(day).or_default().entry(project_of(&l.cwd)).or_insert(0);
                *e = e.saturating_add(tokens);
            }
        }
        if !l.session_id.is_empty() && !msg.model.starts_with('<') {
            let s = self.sessions.entry(l.session_id.clone()).or_insert_with(|| Session { id: l.session_id.clone(), ..Session::default() });
            s.wsl = st.wsl;
            if ts >= s.last {
                s.last = ts;
                s.model = model_name(&msg.model);
                if !l.cwd.is_empty() {
                    s.cwd = l.cwd.chars().take(260).collect();
                }
            }
        }
    }

    /// Lê o que há de novo em `path` (desde o último offset). Arquivo menor que antes (reescrito) é lido
    /// do zero.
    fn read_file(&mut self, path: &Path, len: u64, wsl: bool, local_day: &mut impl FnMut(i64) -> Option<Day>) {
        let key = path.to_string_lossy().into_owned();
        let mut st = self.files.remove(&key).unwrap_or_default();
        if len < st.len {
            st = FileState::default();
        }
        st.wsl = wsl;
        if len > st.len
            && let Ok(mut f) = std::fs::File::open(path)
            && f.seek(std::io::SeekFrom::Start(st.len)).is_ok()
        {
            let mut r = std::io::BufReader::with_capacity(64 * 1024, f);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                // `take` limita a linha: maior que o teto é pulada até o próximo `\n`.
                let n = match (&mut r).take(MAX_LINE as u64).read_until(b'\n', &mut buf) {
                    Ok(n) => n,
                    Err(_) => break,
                };
                if n == 0 {
                    break;
                }
                if buf.last() != Some(&b'\n') {
                    if n < MAX_LINE {
                        break; // linha ainda sendo escrita: fica para a próxima leitura
                    }
                    // Linha gigante: descarta até o fim dela.
                    let mut skipped = n as u64;
                    let mut sink = Vec::new();
                    loop {
                        sink.clear();
                        match (&mut r).take(MAX_LINE as u64).read_until(b'\n', &mut sink) {
                            Ok(0) | Err(_) => return self.keep(key, st),
                            Ok(k) => {
                                skipped += k as u64;
                                if sink.last() == Some(&b'\n') {
                                    break;
                                }
                            }
                        }
                    }
                    st.len += skipped;
                    continue;
                }
                st.len += n as u64;
                self.line(&buf, &mut st, local_day);
            }
        }
        self.keep(key, st);
    }

    fn keep(&mut self, key: String, st: FileState) {
        self.files.insert(key, st);
    }

    /// Esquece dias velhos, sessões além das recentes e arquivos que sumiram (`seen`) das raízes lidas agora
    /// (`roots`). Os de uma raiz não lida (WSL desligado) ficam: senão seriam contados de novo depois.
    fn prune(&mut self, oldest: &str, seen: &std::collections::HashSet<String>, roots: &[PathBuf]) {
        self.days.retain(|d, _| d.as_str() >= oldest);
        self.files.retain(|k, _| seen.contains(k) || !roots.iter().any(|r| Path::new(k).starts_with(r)));
        if self.sessions.len() > KEEP_SESSIONS {
            // As fixadas ficam (não contam no teto).
            let mut v: Vec<(String, i64)> = self.sessions.iter().filter(|(k, _)| !self.keep.contains(*k)).map(|(k, s)| (k.clone(), s.last)).collect();
            v.sort_by_key(|(_, last)| std::cmp::Reverse(*last));
            for (k, _) in v.into_iter().skip(KEEP_SESSIONS) {
                self.sessions.remove(&k);
            }
        }
    }
}

/// `.jsonl` de `projects` (um nível de projeto, mais `<sessão>/subagents/*.jsonl`), com o tamanho. Sem
/// seguir links.
fn transcripts(projects: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let dir = |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten();
    for proj in dir(projects).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        for e in dir(&proj.path()) {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_file() && p.extension().is_some_and(|x| x == "jsonl") {
                if let Ok(m) = e.metadata() {
                    out.push((p, m.len()));
                }
            } else if t.is_dir() {
                // `subagents` só se for pasta de verdade (não segue link nem junção).
                let sub = p.join("subagents");
                if !std::fs::symlink_metadata(&sub).is_ok_and(|m| m.is_dir()) {
                    continue;
                }
                for s in dir(&sub) {
                    let sp = s.path();
                    if s.file_type().is_ok_and(|t| t.is_file())
                        && sp.extension().is_some_and(|x| x == "jsonl")
                        && let Ok(m) = s.metadata()
                    {
                        out.push((sp, m.len()));
                    }
                }
            }
        }
    }
    out
}

/// Lê o índice gravado (versão diferente ou ilegível = novo).
pub fn load(path: &Path) -> Index {
    let ok = std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_INDEX);
    let i = ok.then(|| std::fs::read(path).ok()).flatten().and_then(|b| serde_json::from_slice::<Index>(&b).ok());
    i.filter(|i| i.v == VERSION).unwrap_or_else(Index::fresh)
}

/// Dia local por hora UTC (uma conversão do Windows por hora, não por linha).
fn day_cache() -> impl FnMut(i64) -> Option<Day> {
    let mut cache: HashMap<i64, Option<Day>> = HashMap::new();
    move |ts: i64| {
        cache
            .entry(ts.div_euclid(3600))
            .or_insert_with(|| frog_devland_win::system::local_time(ts).map(|t| format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)))
            .clone()
    }
}

/// Varredura completa das raízes `(pasta projects, é do WSL)`: lê o novo de cada `.jsonl` e esquece o que
/// sumiu delas. `today` = dia local de hoje. Não grava (ver [`save`]).
pub fn scan(index: &mut Index, roots: &[(PathBuf, bool)], today: (u16, u8, u8)) {
    let mut local_day = day_cache();
    let mut seen = std::collections::HashSet::new();
    for (root, wsl) in roots {
        for (p, len) in transcripts(root) {
            index.read_file(&p, len, *wsl, &mut local_day);
            seen.insert(p.to_string_lossy().into_owned());
        }
    }
    let scanned: Vec<PathBuf> = roots.iter().map(|(r, _)| r.clone()).collect();
    let (y, m, d) = today;
    let oldest = days_from_civil(y as i64, m as i64, d as i64) - (KEEP_DAYS - 1);
    index.prune(&day_string(oldest), &seen, &scanned);
}

/// Lê o novo só destes `.jsonl` (os que o vigia ou a status line apontaram), sem varrer as pastas.
pub fn read_paths(index: &mut Index, paths: &[(PathBuf, bool)]) {
    let mut local_day = day_cache();
    for (p, wsl) in paths {
        if let Ok(m) = std::fs::symlink_metadata(p)
            && m.is_file()
        {
            index.read_file(p, m.len(), *wsl, &mut local_day);
        }
    }
}

/// Grava o índice em `path` (tmp + rename). Contagens e offsets vão juntos: perder uma gravação só faz
/// reler o que ela tinha, sem contar duas vezes.
pub fn save(index: &Index, path: &Path) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_vec(index) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// Dias desde 1970 → `AAAA-MM-DD`.
pub fn day_string(days: i64) -> Day {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Inverso de [`days_from_civil`].
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(ts: i64) -> Option<Day> {
        Some(day_string(ts.div_euclid(86_400)))
    }

    #[test]
    fn timestamps() {
        assert_eq!(parse_ts("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_ts("2023-11-14T22:13:20.000Z"), Some(1_700_000_000));
        assert_eq!(parse_ts("2023-11-14T22:13:20+03:00"), None);
        assert_eq!(parse_ts("lixo"), None);
        for d in [-1000, 0, 19_000, 20_439] {
            let (y, m, dd) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
    }

    #[test]
    fn models_and_projects() {
        assert_eq!(model_name("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(model_name("claude-sonnet-4-5-20250929"), "Sonnet 4.5");
        assert_eq!(model_name("claude-haiku-5-5"), "Haiku 5.5");
        assert_eq!(model_name("gpt"), "gpt");
        assert_eq!(project_of(r"C:\Users\eu\projects\frog-devland\"), "frog-devland");
        assert_eq!(project_of("/home/eu/x"), "x");
    }

    const A: &str = r#"{"type":"assistant","timestamp":"2026-12-17T10:00:00.000Z","cwd":"C:\\p\\frog","sessionId":"s1","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":100,"cache_read_input_tokens":9999}}}"#;

    #[test]
    fn counts_dedupes_and_titles() {
        let mut i = Index::fresh();
        let mut st = FileState::default();
        let mut f = day;
        i.line(A.as_bytes(), &mut st, &mut f);
        i.line(A.as_bytes(), &mut st, &mut f); // repetida: não conta de novo
        i.line(br#"{"type":"ai-title","aiTitle":"Bug de resize","sessionId":"s1"}"#, &mut st, &mut f);
        i.line(br#"{"type":"user","message":{"content":"oi"}}"#, &mut st, &mut f);
        i.line(b"{quebrado", &mut st, &mut f);
        assert_eq!(i.days["2026-12-17"]["frog"], 115, "sem leitura de cache");
        let s = &i.sessions["s1"];
        assert_eq!((s.title.as_str(), s.model.as_str(), s.cwd.as_str()), ("Bug de resize", "Opus 5.5", r"C:\p\frog"));
    }

    #[test]
    fn incremental_reads_only_complete_lines() {
        let dir = std::env::temp_dir().join(format!("devland-claude-idx-{}", std::process::id()));
        let proj = dir.join("projects").join("C--p-frog");
        std::fs::create_dir_all(&proj).unwrap();
        let file = proj.join("s1.jsonl");
        let half = &A[..40];
        std::fs::write(&file, format!("{A}\n{half}")).unwrap();
        let mut i = Index::fresh();
        let mut f = day;
        let len = std::fs::metadata(&file).unwrap().len();
        i.read_file(&file, len, false, &mut f);
        assert_eq!(i.days["2026-12-17"]["frog"], 115);
        // Termina a linha (outra mensagem): só ela é lida.
        let rest = A[40..].replace("\"m1\"", "\"m2\"");
        let full = format!("{A}\n{}{rest}\n", &A[..40]);
        std::fs::write(&file, full).unwrap();
        let len = std::fs::metadata(&file).unwrap().len();
        i.read_file(&file, len, false, &mut f);
        assert_eq!(i.days["2026-12-17"]["frog"], 230);
        assert_eq!(i.files[&file.to_string_lossy().into_owned()].len, len);
        assert_eq!(transcripts(&dir.join("projects")).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unscanned_root_keeps_offsets() {
        let mut i = Index::fresh();
        let (win, wsl) = (r"C:\u\.claude\projects\p\a.jsonl", r"\\wsl.localhost\Ubuntu\home\eu\.claude\projects\p\b.jsonl");
        for k in [win, wsl] {
            i.files.insert(k.into(), FileState { len: 10, ..FileState::default() });
        }
        // Só o Windows foi lido (WSL desligado) e o arquivo dele sumiu: o do WSL fica com o offset.
        i.prune("2000-01-01", &Default::default(), &[PathBuf::from(r"C:\u\.claude\projects")]);
        assert!(!i.files.contains_key(win));
        assert_eq!(i.files[wsl].len, 10);
    }

    #[test]
    fn prune_old_days_and_sessions() {
        let mut i = Index::fresh();
        i.days.insert("2026-01-01".into(), BTreeMap::new());
        i.days.insert("2026-12-01".into(), BTreeMap::new());
        for n in 0..(KEEP_SESSIONS + 5) {
            i.sessions.insert(n.to_string(), Session { last: n as i64, ..Session::default() });
        }
        i.keep.insert("1".into());
        i.prune("2026-10-19", &Default::default(), &[]);
        assert_eq!(i.days.keys().collect::<Vec<_>>(), ["2026-12-01"]);
        assert_eq!(i.sessions.len(), KEEP_SESSIONS + 1, "a fixada não conta no teto");
        assert!(!i.sessions.contains_key("0"), "as mais antigas saem");
        assert!(i.sessions.contains_key("1"), "a fixada fica, mesmo antiga");
    }
}
