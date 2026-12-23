//! Sessões dos agentes que não documentam o próprio arquivo (Copilot CLI e opencode): quem responde é o CLI deles,
//! chamado no início e quando a ilha volta à tela (no máximo a cada [`EVERY`]), só se a pessoa já usou o agente. Nada
//! fica rodando depois. O Antigravity só lista com login: fora. Bloqueia: fora da UI.
use crate::index::{Session, parse_ts};
use agents::Kind;
use serde_json::Value;
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

/// Intervalo mínimo entre duas consultas.
pub const EVERY: Duration = Duration::from_secs(5 * 60);
/// Prazo de cada CLI.
const LIMIT: Duration = Duration::from_secs(20);
/// Teto da resposta.
const MAX: usize = 2 * 1024 * 1024;
/// Sessões por agente (as mais recentes).
const MAX_SESSIONS: usize = 100;

/// As sessões dos dois, lidas ao mesmo tempo. `None` = o CLI não respondeu; ausente ou sem uso = lista vazia.
pub fn read() -> [(Kind, Option<Vec<Session>>); 2] {
    let ask = |k: Kind, dir: std::path::PathBuf, f: fn(&Path) -> Option<Vec<Session>>| match dir.is_dir().then(|| k.detect()).flatten() {
        Some(exe) => f(&exe).or_else(|| {
            eprintln!("[frog-devland] {}: a lista de sessões não veio", k.name());
            None
        }),
        None => Some(Vec::new()),
    };
    let Some(home) = frog_devland_win::system::user_profile() else { return [(Kind::Copilot, None), (Kind::Opencode, None)] };
    std::thread::scope(|s| {
        let c = s.spawn(|| ask(Kind::Copilot, Kind::Copilot.config_home(home).join("session-state"), copilot));
        let o = ask(Kind::Opencode, agents::opencode_data(home), opencode);
        [(Kind::Copilot, c.join().ok().flatten()), (Kind::Opencode, o)]
    })
}

/// Junta a consulta ao que já havia (quem não respondeu fica com a lista anterior). `true` = mudou. Puro.
pub fn merge(all: &mut Vec<Session>, new: [(Kind, Option<Vec<Session>>); 2]) -> bool {
    let old = all.clone();
    for (k, v) in new.into_iter().filter_map(|(k, v)| Some((k, v?))) {
        all.retain(|s| s.kind != k);
        all.extend(v);
    }
    // A ordem entre os dois agentes não importa (a tela ordena).
    all.sort_by(|a, b| (b.last, &a.id).cmp(&(a.last, &b.id)));
    *all != old
}

/// `copilot sessions list --json`: não abre sessão nem pede login.
fn copilot(exe: &Path) -> Option<Vec<Session>> {
    let args = ["--no-auto-update", "sessions", "list", "--json", "--limit", "100"];
    let (ok, out, _) = frog_devland_win::launch::output_timeout(exe, &args, MAX, Some(LIMIT)).ok()?;
    let v: Value = serde_json::from_slice(&out).ok().filter(|_| ok)?;
    Some(sessions(Kind::Copilot, v.get("sessions")?, ["resumeId", "name", "modifiedAt"]))
}

/// `opencode acp`: `initialize`, espera, `session/list` (o `session list` do CLI só mostra o projeto atual).
fn opencode(exe: &Path) -> Option<Vec<Session>> {
    let dir = frog_devland_win::app::local_dir().filter(|d| d.is_dir())?;
    // Soltar o job no fim encerra o processo e os filhos.
    let (mut child, job) = frog_devland_win::launch::spawn_duplex(exe, &["acp"], &dir, &[], &[("OPENCODE_DISABLE_AUTOUPDATE", "1")]).ok()?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    // A leitura termina sozinha quando o processo cai (pipe fechado).
    let reader = std::thread::Builder::new().name("devland-acp".into()).stack_size(256 * 1024).spawn(move || {
        let Some(out) = stdout else { return };
        for line in std::io::BufReader::new(out.take(MAX as u64)).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str(&line)
                && tx.send(v).is_err()
            {
                return;
            }
        }
    });
    let end = Instant::now() + LIMIT;
    let ask = |stdin: &mut std::process::ChildStdin, id: u64, method: &str, params: Value| -> Option<Value> {
        writeln!(stdin, "{}", serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).and_then(|()| stdin.flush()).ok()?;
        loop {
            let mut v = rx.recv_timeout(end.saturating_duration_since(Instant::now())).ok()?;
            if v.get("id").and_then(Value::as_u64) == Some(id) && v.get("method").is_none() {
                return v.get_mut("result").map(Value::take);
            }
        }
    };
    let list = stdin.and_then(|mut i| {
        ask(&mut i, 1, "initialize", serde_json::json!({ "protocolVersion": 1, "clientCapabilities": {} }))?;
        ask(&mut i, 2, "session/list", serde_json::json!({}))
    });
    drop(job);
    let _ = child.kill();
    let _ = child.wait();
    // Sem `join`: se o job não existiu, um neto com o pipe aberto prenderia esta thread.
    drop(reader);
    Some(sessions(Kind::Opencode, list?.get("sessions")?, ["sessionId", "title", "updatedAt"]))
}

/// Lista do CLI → sessões, com id e pasta conferidos. `keys` = campos do id, do título e da última atividade. Puro.
fn sessions(kind: Kind, list: &Value, keys: [&str; 3]) -> Vec<Session> {
    let one = |v: &Value| {
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        let id = s(keys[0]).filter(|i| agents::session_id_of(kind, i))?;
        let cwd = s("cwd").filter(|c| frog_devland_env::local_path(Path::new(c)))?;
        // Título que o opencode põe antes da 1ª resposta: o mesmo que não ter.
        let title = s(keys[1]).filter(|t| !t.starts_with("New session - ")).unwrap_or_default();
        let title = title.lines().next().unwrap_or_default().chars().filter(|c| !c.is_control()).take(80).collect();
        Some(Session { id: id.into(), cwd: cwd.into(), title, last: s(keys[2]).and_then(parse_ts)?, kind, ..Session::default() })
    };
    let mut v: Vec<Session> = list.as_array().into_iter().flatten().filter_map(one).collect();
    v.sort_by_key(|s| std::cmp::Reverse(s.last));
    v.truncate(MAX_SESSIONS);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Respostas dos binários reais (Copilot 1.0.129, opencode 2.6.5), com as pastas trocadas.
    #[test]
    fn real_answers() {
        let c: Value = serde_json::from_str(r#"[{"source":"local","resumeId":"2e18a19b-11d9-44f1-936b-1c40e5bde42b","taskId":null,"name":"Sessao teste","createdAt":"2026-12-20T10:00:00Z","modifiedAt":"2026-12-23T00:59:50.768Z","cwd":"C:\\p\\a","repository":null,"branch":null}]"#).unwrap();
        let v = sessions(Kind::Copilot, &c, ["resumeId", "name", "modifiedAt"]);
        assert_eq!((v.len(), v[0].title.as_str(), v[0].cwd.as_str(), v[0].kind), (1, "Sessao teste", r"C:\p\a", Kind::Copilot));
        assert_eq!(Some(v[0].last), parse_ts("2026-12-23T00:59:50Z"));
        let o: Value = serde_json::from_str(r#"[{"sessionId":"ses_d5f979e14ffeQROKICbBOwN0av","cwd":"C:\\p\\a","title":"New session - 2026-12-23T00:58:45.174Z","updatedAt":"2026-12-23T00:58:45.174Z"},{"sessionId":"ses_d5f979e05ffeeietfY2UpHGoLg","cwd":"C:\\p\\b","title":"Ajustar rotas","updatedAt":"2026-12-23T00:58:46Z"}]"#).unwrap();
        let v = sessions(Kind::Opencode, &o, ["sessionId", "title", "updatedAt"]);
        assert_eq!(v.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Ajustar rotas", ""], "mais recente primeiro; título automático some");
    }

    #[test]
    fn hostile_entries_are_dropped() {
        let v: Value = serde_json::from_str(r#"[{"sessionId":"--help-me-now","cwd":"C:\\p","title":"x","updatedAt":"2026-12-23T00:58:45Z"},{"sessionId":"ses_d5f979e14ffe","cwd":"\\\\srv\\x","title":"x","updatedAt":"2026-12-23T00:58:45Z"},{"sessionId":"ses_d5f979e14ffe","cwd":"C:\\p","title":"x"},7]"#).unwrap();
        assert!(sessions(Kind::Opencode, &v, ["sessionId", "title", "updatedAt"]).is_empty(), "id, UNC, sem data");
        assert!(sessions(Kind::Opencode, &Value::Null, ["sessionId", "title", "updatedAt"]).is_empty());
    }

    #[test]
    fn a_failed_query_keeps_the_last_list() {
        let s = |k, id: &str, last| Session { id: id.into(), kind: k, last, ..Session::default() };
        let mut all = Vec::new();
        assert!(merge(&mut all, [(Kind::Copilot, Some(vec![s(Kind::Copilot, "c", 1)])), (Kind::Opencode, Some(vec![s(Kind::Opencode, "o", 2)]))]));
        assert!(!merge(&mut all, [(Kind::Copilot, None), (Kind::Opencode, None)]) && all.len() == 2, "ninguém respondeu: fica");
        assert!(merge(&mut all, [(Kind::Copilot, Some(Vec::new())), (Kind::Opencode, None)]));
        assert_eq!(all.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["o"], "desinstalado sai; o outro fica");
    }

    /// Com o binário de verdade (`OPENCODE_EXE`, `COPILOT_EXE`; perfil pelo ambiente): `cargo test -- --ignored`.
    #[test]
    #[ignore = "precisa dos CLIs"]
    fn live() {
        for (var, f) in [("COPILOT_EXE", copilot as fn(&Path) -> Option<Vec<Session>>), ("OPENCODE_EXE", opencode)] {
            let Some(exe) = std::env::var_os(var) else { continue };
            let t = Instant::now();
            let v = f(Path::new(&exe)).expect("resposta");
            println!("{var}: {} em {:?}: {v:?}", v.len(), t.elapsed());
            assert!(!v.is_empty());
        }
    }
}
