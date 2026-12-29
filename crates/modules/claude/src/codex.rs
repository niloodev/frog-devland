//! Sessões e limites do Codex CLI, para a ilha dos agentes: os "rollouts" em
//! `$CODEX_HOME/sessions/AAAA/MM/DD/rollout-*.jsonl` (padrão `~/.codex`) e, no WSL, `~/.codex/sessions` da distro. Leitura tolerante (linha que não
//! entende é pulada), só o começo (id, pasta, 1ª mensagem) e o fim (última atividade, modelo, limites) de cada
//! arquivo, com teto. Sem processo: nada de `codex app-server` vivo. Bloqueia: fora da UI.
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use crate::index::Session;
use std::path::{Path, PathBuf};

/// Bytes lidos do começo e do fim de cada rollout.
const HEAD: u64 = 64 * 1024;
const TAIL: u64 = 64 * 1024;
/// Rollouts lidos (os mais recentes).
const MAX_FILES: usize = 60;

/// O que há numa pasta do Codex: sessões (mais recentes primeiro) e os limites mais novos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    /// Sessões.
    pub sessions: Vec<Session>,
    /// Limites.
    pub limits: Option<Limits>,
}

/// As duas origens guardadas entre as varreduras (cada etapa relê só a sua).
#[derive(Debug, Default)]
pub struct Cache {
    windows: Option<Snapshot>,
    wsl: Option<(String, Snapshot)>,
}

/// O que reler do Codex numa varredura.
#[derive(Debug, Clone, Copy)]
pub enum Scan<'a> {
    /// Nada (vale o que já foi lido).
    Keep,
    /// O do Windows.
    Windows,
    /// O da distro: a pasta do usuário dela em UNC (`None` = parada; fica o que já foi lido dela).
    Wsl(&'a str, Option<&'a Path>),
}

impl Cache {
    /// Relê o que `scan` pede. Bloqueia (disco).
    pub fn refresh(&mut self, scan: Scan) {
        if matches!(scan, Scan::Windows) || self.windows.is_none() {
            self.windows = Some(home().map(|h| read(&h, false)).unwrap_or_default());
        }
        if let Scan::Wsl(distro, user) = scan {
            match user {
                Some(u) => self.wsl = Some((distro.to_owned(), read(&u.join(".codex"), true))),
                None if self.wsl.as_ref().is_some_and(|(d, _)| d != distro) => self.wsl = None,
                None => {}
            }
        }
    }

    /// Todas as sessões e os limites vistos por último (a conta costuma ser a mesma dos dois lados).
    pub fn all(&self) -> (Vec<&Session>, Option<Limits>) {
        let parts = [self.windows.as_ref(), self.wsl.as_ref().map(|(_, r)| r)];
        let sessions = parts.iter().flatten().flat_map(|r| &r.sessions).collect();
        (sessions, parts.iter().flatten().filter_map(|r| r.limits).max_by_key(|l| l.at))
    }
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

/// Pasta do Codex (`agents::codex_home`: `$CODEX_HOME` local ou `~/.codex`).
pub fn home() -> Option<PathBuf> {
    frog_devland_win::system::user_profile().map(agents::codex_home)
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
    let rest = line.get(line.find(KEY)? + KEY.len()..)?;
    crate::index::parse_ts(&rest[..rest.find('"')?])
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
            let at = v.get("timestamp").and_then(Value::as_str).and_then(crate::index::parse_ts).unwrap_or(0);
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
    let session = id.filter(|i| agents::session_id_ok(i)).map(|id| Session { id, cwd: cwd.unwrap_or_default(), title: title.unwrap_or_default(), model, last, kind: agents::Kind::Codex, ..Session::default() });
    (session, limits)
}

/// Lê a pasta do Codex `home` (`wsl` = da distro, por UNC). Bloqueia.
fn read(home: &Path, wsl: bool) -> Snapshot {
    let mut sessions = Vec::new();
    let mut best: Option<Limits> = None;
    for p in rollouts(home) {
        let Some((h, t)) = head_tail(&p) else { continue };
        let (s, l) = parse(&h, &t);
        sessions.extend(s.map(|s| Session { wsl, ..s }));
        if let Some(l) = l
            && best.is_none_or(|b| l.at > b.at)
        {
            best = Some(l);
        }
    }
    sessions.sort_by_key(|s| std::cmp::Reverse(s.last));
    Snapshot { sessions, limits: best }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso() {
        assert_eq!(quick_ts(r#"{"timestamp":"1970-01-01T00:00:00Z","type":"x"}"#), Some(0));
        assert_eq!(quick_ts(r#"{"timestamp":"2026-12-01T12:00:00.123Z","type":"x"}"#), Some(1_796_126_400));
        assert_eq!(quick_ts(r#"{"timestamp":"2026-13-01T12:00:00Z"}"#), None, "mês fora da faixa");
        assert_eq!(quick_ts(r#"{"timestamp":"lixo"}"#), None);
        assert_eq!(quick_ts(r#"{"timestamp":"2026-12-01T12:00:00Z"#), None, "sem a aspa do fim");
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
    fn as_duas_origens() {
        let dir = std::env::temp_dir().join(format!("devland-codex-wsl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let day = dir.join(".codex/sessions/2026/12/01");
        std::fs::create_dir_all(&day).unwrap();
        let line = r#"{"timestamp":"2026-12-01T12:00:00Z","type":"session_meta","payload":{"id":"0199aa11-2233","cwd":"/home/dev/loja"}}
{"timestamp":"2026-12-01T12:05:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":42.0}}}}"#;
        std::fs::write(day.join("rollout-a.jsonl"), line).unwrap();
        // O do Windows já lido (fixo, para o teste não olhar o perfil de quem roda).
        let old = Limits { at: 10, ..Limits::default() };
        let mut c = Cache { windows: Some(Snapshot { sessions: Vec::new(), limits: Some(old) }), wsl: None };
        c.refresh(Scan::Wsl("Ubuntu", Some(&dir)));
        let (s, l) = c.all();
        assert!(s.len() == 1 && s[0].wsl && s[0].cwd == "/home/dev/loja");
        assert!(l.unwrap().at > old.at, "vale o visto por último");
        c.refresh(Scan::Wsl("Ubuntu", None));
        assert_eq!(c.all().0.len(), 1, "distro parada: fica o que já foi lido");
        c.refresh(Scan::Wsl("Debian", None));
        assert!(c.all().0.is_empty(), "outra distro");
        let _ = std::fs::remove_dir_all(&dir);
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
