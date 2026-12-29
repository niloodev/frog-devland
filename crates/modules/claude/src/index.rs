//! Índice incremental dos transcripts do Claude Code (`~/.claude/projects/**/*.jsonl`): as sessões
//! recentes (um `index.json` antigo com `days` é lido e regravado sem eles).
//! Formato interno do Claude Code: linha estranha é ignorada, nunca erro.
//! Só bytes novos são lidos (offset por arquivo); o índice fica em `%LOCALAPPDATA%\<app>\claude`.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Read, Seek};
use std::path::{Path, PathBuf};

/// Versão do `index.json` (outra = reconstrói).
const VERSION: u32 = 2;
/// Sessões guardadas.
const KEEP_SESSIONS: usize = 60;
/// Ids recentes por arquivo, em hash (o Claude Code repete a mesma mensagem em linhas seguidas).
const RECENT_IDS: usize = 4;
/// Teto de uma linha lida (respostas enormes são puladas sem guardar na memória).
const MAX_LINE: usize = 8 * 1024 * 1024;
/// Trecho do fim onde o nome é procurado num arquivo já lido (`Index::find_name`).
const NAME_TAIL: u64 = 256 * 1024;
/// Linha com o nome da sessão.
const CUSTOM: &[u8] = br#""type":"custom-title""#;
/// Teto do `index.json`.
const MAX_INDEX: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileState {
    /// Bytes já lidos (sempre no fim de uma linha completa).
    len: u64,
    #[serde(default)]
    recent: VecDeque<u64>,
    /// Transcript do Claude Code do WSL.
    #[serde(default)]
    wsl: bool,
    /// O nome já foi procurado no trecho lido antes de o índice guardar nomes.
    #[serde(default)]
    named: bool,
}

/// Uma sessão do Claude Code.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    /// Pasta em que rodou.
    pub cwd: String,
    /// Título gerado pelo Claude Code (`ai-title`), se houver.
    pub title: String,
    /// Nome dado no Claude Code (`custom-title`: `/rename`, `--name` ou uma ramificação), se houver.
    #[serde(default)]
    pub custom: String,
    /// Modelo da última resposta ("Opus 5.5").
    pub model: String,
    /// Última resposta (Unix, s).
    pub last: i64,
    /// Sessão do Claude Code do WSL.
    #[serde(default)]
    pub wsl: bool,
    /// De qual agente (o índice gravado só tem as do Claude Code).
    #[serde(skip)]
    pub kind: agents::Kind,
}

/// O índice persistido.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    v: u32,
    files: HashMap<String, FileState>,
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
    #[serde(rename = "customTitle", default)]
    custom_title: String,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: String,
    #[serde(default)]
    model: String,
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

/// Título de uma linha, sem controles, com teto.
fn clean(t: &str) -> String {
    t.chars().filter(|c| !c.is_control()).take(120).collect()
}

/// FNV-1a de 64 bits (estável entre versões do Rust: o hash fica gravado no índice).
fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, &x| (h ^ x as u64).wrapping_mul(0x0100_0000_01b3))
}

impl Index {
    fn fresh() -> Self {
        Index { v: VERSION, ..Index::default() }
    }

    /// Processa uma linha do transcript.
    fn line(&mut self, raw: &[u8], st: &mut FileState) {
        // Filtro barato antes do parse (SIMD): só respostas e títulos interessam.
        let has = |pat: &[u8]| memchr::memmem::find(raw, pat).is_some();
        // Linhas de título são curtas: as grandes (resultados de ferramentas) só pagam uma busca.
        let small = raw.len() <= 64 * 1024;
        if !has(br#""type":"assistant""#) && !(small && (has(br#""type":"ai-title""#) || has(CUSTOM))) {
            return;
        }
        let Ok(l) = serde_json::from_slice::<Line>(raw) else { return };
        let custom = l.kind == "custom-title";
        if custom || l.kind == "ai-title" {
            if !l.session_id.is_empty() && (custom || !l.ai_title.is_empty()) {
                let s = self.sessions.entry(l.session_id.clone()).or_insert_with(|| Session { id: l.session_id.clone(), ..Session::default() });
                s.wsl = st.wsl;
                if custom {
                    s.custom = clean(&l.custom_title);
                } else {
                    s.title = clean(&l.ai_title);
                }
            }
            return;
        }
        if l.kind != "assistant" {
            return;
        }
        let (Some(msg), Some(ts)) = (l.message, parse_ts(&l.timestamp)) else { return };
        // Mesma mensagem repetida (uma linha por bloco do conteúdo): lida uma vez.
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
    fn read_file(&mut self, path: &Path, len: u64, wsl: bool) {
        let key = path.to_string_lossy().into_owned();
        let mut st = self.files.remove(&key).unwrap_or_default();
        if len < st.len {
            st = FileState::default();
        }
        st.wsl = wsl;
        // Índice de antes dos nomes: só o fim do que já foi lido (o Claude Code repete o nome ao longo do arquivo).
        if !st.named && path.file_stem().is_some_and(|s| self.sessions.contains_key(&*s.to_string_lossy())) {
            self.find_name(path, &mut st);
        }
        st.named = true;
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
                self.line(&buf, &mut st);
            }
        }
        self.keep(key, st);
    }

    /// Procura o nome da sessão nos últimos [`NAME_TAIL`] bytes já lidos de `path`.
    fn find_name(&mut self, path: &Path, st: &mut FileState) {
        let from = st.len.saturating_sub(NAME_TAIL);
        let mut buf = Vec::new();
        if let Ok(mut f) = std::fs::File::open(path)
            && f.seek(std::io::SeekFrom::Start(from)).is_ok()
            && f.take(st.len - from).read_to_end(&mut buf).is_ok()
            && let Some(l) = buf.split(|b| *b == b'\n').rev().find(|l| memchr::memmem::find(l, CUSTOM).is_some())
        {
            self.line(l, st);
        }
    }

    fn keep(&mut self, key: String, st: FileState) {
        self.files.insert(key, st);
    }

    /// Esquece sessões além das recentes e arquivos que sumiram (`seen`) das raízes lidas agora
    /// (`roots`). Os de uma raiz não lida (WSL desligado) ficam: senão seriam contados de novo depois.
    fn prune(&mut self, seen: &std::collections::HashSet<String>, roots: &[PathBuf]) {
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

/// Varredura completa das raízes `(pasta projects, é do WSL)`: lê o novo de cada `.jsonl` e esquece o que
/// sumiu delas. Não grava (ver [`save`]).
pub fn scan(index: &mut Index, roots: &[(PathBuf, bool)]) {
    let mut seen = std::collections::HashSet::new();
    for (root, wsl) in roots {
        for (p, len) in transcripts(root) {
            index.read_file(&p, len, *wsl);
            seen.insert(p.to_string_lossy().into_owned());
        }
    }
    let scanned: Vec<PathBuf> = roots.iter().map(|(r, _)| r.clone()).collect();
    index.prune(&seen, &scanned);
}

/// Lê o novo só destes `.jsonl` (os que o vigia ou a status line apontaram), sem varrer as pastas.
pub fn read_paths(index: &mut Index, paths: &[(PathBuf, bool)]) {
    for (p, wsl) in paths {
        if let Ok(m) = std::fs::symlink_metadata(p)
            && m.is_file()
        {
            index.read_file(p, m.len(), *wsl);
        }
    }
}

/// Grava o índice em `path` (tmp + rename). Sessões e offsets vão juntos: perder uma gravação só faz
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        assert_eq!(parse_ts("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_ts("2023-11-14T22:13:20.000Z"), Some(1_700_000_000));
        assert_eq!(parse_ts("2023-11-14T22:13:20+03:00"), None);
        assert_eq!(parse_ts("lixo"), None);
        assert_eq!(days_from_civil(2026, 12, 17) - days_from_civil(2026, 12, 16), 1);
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
    fn sessions_dedupes_and_titles() {
        let mut i = Index::fresh();
        let mut st = FileState::default();
        i.line(A.as_bytes(), &mut st);
        i.line(A.as_bytes(), &mut st); // repetida: lida uma vez
        assert_eq!(st.recent.len(), 1);
        i.line(br#"{"type":"ai-title","aiTitle":"Bug de resize","sessionId":"s1"}"#, &mut st);
        i.line(br#"{"type":"user","message":{"content":"oi"}}"#, &mut st);
        i.line(b"{quebrado", &mut st);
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
        let len = std::fs::metadata(&file).unwrap().len();
        i.read_file(&file, len, false);
        assert!(i.sessions.contains_key("s1"));
        let first = i.files[&file.to_string_lossy().into_owned()].len;
        assert_eq!(first as usize, A.len() + 1, "a linha pela metade fica para depois");
        // Termina a linha (outra mensagem): só ela é lida.
        let rest = A[40..].replace("\"m1\"", "\"m2\"");
        let full = format!("{A}\n{}{rest}\n", &A[..40]);
        std::fs::write(&file, full).unwrap();
        let len = std::fs::metadata(&file).unwrap().len();
        i.read_file(&file, len, false);
        assert_eq!(i.files[&file.to_string_lossy().into_owned()].len, len);
        assert_eq!(transcripts(&dir.join("projects")).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_nome_dado_no_claude_code_e_achado() {
        let name = |n: &str| format!("{{\"type\":\"custom-title\",\"customTitle\":\"{n}\",\"sessionId\":\"s1\"}}\n");
        let mut i = Index::fresh();
        let mut st = FileState::default();
        i.line(name("Loja").as_bytes(), &mut st);
        assert_eq!((i.sessions["s1"].custom.as_str(), i.sessions["s1"].title.as_str()), ("Loja", ""));
        // Índice de uma versão antiga: arquivo já lido, sem o nome. Procura só uma vez, no que já foi lido.
        let dir = std::env::temp_dir().join(format!("devland-claude-name-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s1.jsonl");
        std::fs::write(&file, format!("{A}\n{}{}{A}\n", name("Velho"), name("Novo"))).unwrap();
        let len = std::fs::metadata(&file).unwrap().len();
        let key = file.to_string_lossy().into_owned();
        let mut i = Index::fresh();
        i.sessions.insert("s1".into(), Session { id: "s1".into(), ..Session::default() });
        i.files.insert(key.clone(), FileState { len, ..FileState::default() });
        i.read_file(&file, len, false);
        assert_eq!(i.sessions["s1"].custom, "Novo");
        assert!(i.files[&key].named && i.files[&key].len == len);
        i.sessions.get_mut("s1").unwrap().custom.clear();
        i.read_file(&file, len, false);
        assert_eq!(i.sessions["s1"].custom, "", "não procura de novo");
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
        i.prune(&Default::default(), &[PathBuf::from(r"C:\u\.claude\projects")]);
        assert!(!i.files.contains_key(win));
        assert_eq!(i.files[wsl].len, 10);
    }

    #[test]
    fn prune_old_sessions() {
        let mut i = Index::fresh();
        for n in 0..(KEEP_SESSIONS + 5) {
            i.sessions.insert(n.to_string(), Session { last: n as i64, ..Session::default() });
        }
        i.keep.insert("1".into());
        i.prune(&Default::default(), &[]);
        assert_eq!(i.sessions.len(), KEEP_SESSIONS + 1, "a fixada não conta no teto");
        assert!(!i.sessions.contains_key("0"), "as mais antigas saem");
        assert!(i.sessions.contains_key("1"), "a fixada fica, mesmo antiga");
    }
}
