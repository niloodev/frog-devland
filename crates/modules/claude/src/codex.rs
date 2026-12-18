//! Sessões e limites do Codex CLI, para a ilha dos agentes: os "rollouts" em
//! `$CODEX_HOME/sessions/AAAA/MM/DD/rollout-*.jsonl` (padrão `~/.codex`). Leitura tolerante (linha que não
//! entende é pulada), só o começo (id, pasta, 1ª mensagem) e o fim (última atividade, modelo, limites) de cada
//! arquivo, com teto. Sem processo: nada de `codex app-server` vivo. Bloqueia: fora da UI.
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Bytes lidos do começo e do fim de cada rollout.
const HEAD: u64 = 64 * 1024;
const TAIL: u64 = 64 * 1024;
/// Rollouts lidos (os mais recentes).
const MAX_FILES: usize = 60;

/// Uma sessão do Codex.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    /// Id (UUID) para `codex resume <id>`.
    pub id: String,
    /// Pasta de trabalho.
    pub cwd: String,
    /// 1ª mensagem do usuário (encurtada), como título.
    pub title: String,
    /// Modelo (o último visto).
    pub model: String,
    /// Última atividade (unix).
    pub last: i64,
}

/// Uma janela de limite (`used_percent` 0..100 e quando renova, unix).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// Uso (0..100).
    pub pct: f32,
    /// Renova (unix), se o Codex disse.
    pub resets_at: Option<i64>,
    /// Tamanho da janela (minutos).
    pub minutes: Option<u32>,
}

/// Limites vistos no rollout mais recente que tinha `rate_limits`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Limits {
    /// Janela curta (5 h).
    pub primary: Option<Window>,
    /// Janela longa (semana).
    pub secondary: Option<Window>,
    /// Quando foi visto (unix).
    pub at: i64,
}

/// `$CODEX_HOME` (se for um caminho local absoluto) ou `~/.codex`.
pub fn home() -> Option<PathBuf> {
    let env = std::env::var_os("CODEX_HOME").map(PathBuf::from).filter(|p| frog_devland_env::local_path(p));
    env.or_else(|| frog_devland_win::system::user_profile().map(|p| p.join(".codex")))
}

/// Os rollouts mais recentes (por data de modificação), sem seguir link. As pastas são `AAAA/MM/DD`: desce
/// da mais nova para a mais velha (pelo nome) e para ao juntar [`MAX_FILES`], terminando o dia em curso
/// (folga para ordenar por data dentro dele).
fn rollouts(home: &Path) -> Vec<PathBuf> {
    let mut out: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    collect(&home.join("sessions"), 0, &mut out);
    out.sort_by_key(|x| std::cmp::Reverse(x.0));
    out.into_iter().take(MAX_FILES).map(|(_, p)| p).collect()
}

/// Rollouts de `dir` e, até a profundidade 3, das subpastas em ordem decrescente de nome.
fn collect(dir: &Path, depth: u8, out: &mut Vec<(std::time::SystemTime, PathBuf)>) {
    let mut dirs = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let p = e.path();
        if ft.is_dir() && depth < 3 {
            dirs.push(p);
        } else if ft.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl")) {
            let m = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            out.push((m, p));
        }
    }
    dirs.sort_unstable_by(|a, b| b.file_name().cmp(&a.file_name()));
    for d in dirs {
        if out.len() >= MAX_FILES {
            break;
        }
        collect(&d, depth + 1, out);
    }
}

/// Começo e fim do arquivo, sem sobreposição: o fim começa depois do começo e numa linha inteira (vazio
/// quando o arquivo cabe no começo).
fn head_tail(p: &Path) -> Option<(String, String)> {
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = Vec::new();
    (&mut f).take(HEAD).read_to_end(&mut head).ok()?;
    let mut tail = Vec::new();
    if len > HEAD {
        let from = HEAD.max(len - TAIL);
        f.seek(SeekFrom::Start(from)).ok()?;
        f.take(len - from).read_to_end(&mut tail).ok()?;
        // Começo no meio de uma linha: ela é pulada (colado no começo, só se ele não terminou numa linha).
        let whole = from == HEAD && head.last() == Some(&b'\n');
        if !whole && let Some(i) = tail.iter().position(|b| *b == b'\n') {
            tail.drain(..=i);
        }
    }
    Some((String::from_utf8_lossy(&head).into_owned(), String::from_utf8_lossy(&tail).into_owned()))
}

/// Só estas linhas interessam (filtro barato antes do `serde_json`).
fn wanted(line: &str) -> bool {
    ["session_meta", "turn_context", "token_count", "user_message", r#""role":"user""#].iter().any(|k| line.contains(k))
}

/// `"timestamp":"…"` da linha sem montar o JSON (para a última atividade das linhas puladas).
fn quick_ts(line: &str) -> Option<i64> {
    const KEY: &str = r#""timestamp":""#;
    let i = line.find(KEY)? + KEY.len();
    iso_to_unix(line.get(i..)?)
}

/// `2025-09-10T12:34:56.789Z` → unix (UTC). Puro.
pub fn iso_to_unix(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |a: usize, n: usize| std::str::from_utf8(b.get(a..a + n)?).ok()?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (num(0, 4)?, num(5, 2)?, num(8, 2)?, num(11, 2)?, num(14, 2)?, num(17, 2)?);
    // Dias desde 1970 (algoritmo de Howard Hinnant).
    let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + se)
}

fn text_of(content: &Value) -> Option<String> {
    content.as_array()?.iter().find_map(|c| c.get("text").and_then(Value::as_str)).map(str::to_owned)
}

/// Título: a 1ª linha da mensagem, até 80 caracteres (sem os blocos que o Codex injeta, como `<environment_context>`).
fn title_from(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || t.starts_with('<') {
        return None;
    }
    let line = t.lines().next().unwrap_or(t).trim();
    Some(line.chars().take(80).collect())
}

fn window(v: &Value, line_at: i64) -> Option<Window> {
    let pct = v.get("used_percent")?.as_f64()? as f32;
    let resets_at = v.get("resets_at").and_then(Value::as_i64).or_else(|| v.get("resets_in_seconds").and_then(Value::as_i64).map(|s| line_at + s));
    let minutes = v.get("window_minutes").and_then(Value::as_u64).map(|m| m as u32);
    Some(Window { pct: pct.clamp(0.0, 100.0), resets_at, minutes })
}

/// Lê um rollout (começo + fim). Puro (os textos já lidos).
pub fn parse(head: &str, tail: &str) -> (Option<Session>, Option<Limits>) {
    let (mut id, mut cwd, mut title, mut model, mut last) = (None, None, None, String::new(), 0i64);
    let mut limits = None;
    for (i, part) in [head, tail].iter().enumerate() {
        for line in part.lines() {
            if !wanted(line) {
                last = last.max(quick_ts(line).unwrap_or(0));
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            let at = v.get("timestamp").and_then(Value::as_str).and_then(iso_to_unix).unwrap_or(0);
            last = last.max(at);
            let p = v.get("payload").unwrap_or(&Value::Null);
            match v.get("type").and_then(Value::as_str) {
                Some("session_meta") if i == 0 => {
                    id = p.get("id").and_then(Value::as_str).map(str::to_owned);
                    cwd = p.get("cwd").and_then(Value::as_str).map(str::to_owned);
                }
                Some("turn_context") => {
                    if let Some(m) = p.get("model").and_then(Value::as_str) {
                        model = m.to_owned();
                    }
                }
                Some("response_item") if title.is_none() && p.get("role").and_then(Value::as_str) == Some("user") => {
                    title = p.get("content").and_then(text_of).and_then(|t| title_from(&t));
                }
                Some("event_msg") => match p.get("type").and_then(Value::as_str) {
                    Some("user_message") if title.is_none() => title = p.get("message").and_then(Value::as_str).and_then(title_from),
                    Some("token_count") => {
                        if let Some(rl) = p.get("rate_limits").filter(|r| r.is_object()) {
                            limits = Some(Limits { primary: rl.get("primary").and_then(|w| window(w, at)), secondary: rl.get("secondary").and_then(|w| window(w, at)), at });
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
    let session = id.filter(|i| agents::session_id_ok(i)).map(|id| Session { id, cwd: cwd.unwrap_or_default(), title: title.unwrap_or_default(), model, last });
    (session, limits)
}

/// Sessões (mais recentes primeiro) e os limites mais novos. Bloqueia.
pub fn read() -> (Vec<Session>, Option<Limits>) {
    let Some(home) = home() else { return (Vec::new(), None) };
    let mut sessions = Vec::new();
    let mut best: Option<Limits> = None;
    for p in rollouts(&home) {
        let Some((h, t)) = head_tail(&p) else { continue };
        let (s, l) = parse(&h, &t);
        sessions.extend(s);
        if let Some(l) = l
            && best.is_none_or(|b| l.at > b.at)
        {
            best = Some(l);
        }
    }
    sessions.sort_by_key(|s| std::cmp::Reverse(s.last));
    (sessions, best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso() {
        assert_eq!(iso_to_unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_to_unix("2026-12-01T12:00:00.123Z"), Some(1_796_126_400));
        assert_eq!(iso_to_unix("lixo"), None);
    }

    #[test]
    fn rollout() {
        let head = r#"{"timestamp":"2026-12-01T12:00:00Z","type":"session_meta","payload":{"id":"0199aa11-2233-4455-8899-aabbccddeeff","cwd":"C:\\Users\\dev\\loja-web","cli_version":"0.60.0"}}
{"timestamp":"2026-12-01T12:00:01Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}
{"timestamp":"2026-12-01T12:00:02Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Arruma o checkout\nno celular"}]}}
{"timestamp":"2026-12-01T12:00:03Z","type":"turn_context","payload":{"cwd":"C:\\x","model":"gpt-5-codex"}}
quebrada
{"timestamp":"2026-12-01T12:05:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":42.0,"window_minutes":300,"resets_in_seconds":600},"secondary":{"used_percent":18.5,"window_minutes":10080,"resets_at":1796700000}}}}"#;
        let (s, l) = parse(head, head);
        let s = s.unwrap();
        assert_eq!((s.id.as_str(), s.cwd.as_str(), s.title.as_str(), s.model.as_str()), ("0199aa11-2233-4455-8899-aabbccddeeff", r"C:\Users\dev\loja-web", "Arruma o checkout", "gpt-5-codex"));
        assert_eq!(s.last, 1_796_126_400 + 300);
        let l = l.unwrap();
        assert_eq!(l.primary, Some(Window { pct: 42.0, resets_at: Some(1_796_126_400 + 300 + 600), minutes: Some(300) }));
        assert_eq!(l.secondary.unwrap().resets_at, Some(1_796_700_000));
        assert_eq!(parse("{}", "{}"), (None, None));
        // Linha que o filtro pula ainda conta para a última atividade.
        let tail = r#"{"timestamp":"2026-12-01T13:00:00Z","type":"response_item","payload":{"type":"reasoning"}}"#;
        assert_eq!(parse(head, tail).0.unwrap().last, 1_796_126_400 + 3600);
    }

    #[test]
    fn rollouts_do_dia_mais_novo_primeiro() {
        let home = std::env::temp_dir().join(format!("devland-codex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for (day, n) in [("2026/11/30", MAX_FILES), ("2026/12/01", 2)] {
            let d = home.join("sessions").join(day);
            std::fs::create_dir_all(&d).unwrap();
            for i in 0..n {
                std::fs::write(d.join(format!("rollout-{i}.jsonl")), "{}").unwrap();
            }
        }
        let mut old = home.join("sessions/2025/01/01");
        std::fs::create_dir_all(&old).unwrap();
        old.push("rollout-velho.jsonl");
        std::fs::write(&old, "{}").unwrap();
        let got = rollouts(&home);
        assert_eq!(got.len(), MAX_FILES);
        // O dia mais novo entra inteiro; o ano velho nem é aberto (já juntou o bastante).
        assert_eq!(got.iter().filter(|p| p.starts_with(home.join("sessions/2026/12/01"))).count(), 2);
        assert!(!got.contains(&old));
        let _ = std::fs::remove_dir_all(&home);
    }
}
