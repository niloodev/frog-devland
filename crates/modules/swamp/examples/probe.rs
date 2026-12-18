//! Sonda do protocolo: confere uma versão nova do Claude Code **sem gastar token**. Abre uma sessão num
//! lar temporário, manda `initialize` e troca o modo para `plan` e de volta. Imprime a versão e o que mudou.
//!
//! `cargo run -p swamp --example probe` (o `claude` vem do PATH, como no app). Rode a cada atualização
//! do Claude Code e anote em `docs/swamp/SPIKE.md`.

use std::sync::mpsc::channel;
use std::time::Duration;
use swamp::proto::{self, Event};
use swamp::session::{Out, Session, Spec};

fn main() {
    let claude = nilo::claude_exe("").expect("claude não encontrado no PATH");
    let lar = std::env::temp_dir().join(format!("wooglet-probe-{}", std::process::id()));
    std::fs::create_dir_all(&lar).unwrap();
    std::fs::write(lar.join("persona.md"), "Sonda do Frog Devland: não responda nada.").unwrap();
    std::fs::write(lar.join("settings.json"), "{}").unwrap();
    let (tx, rx) = channel();
    let spec = Spec { brain: swamp::session::Brain::Claude, claude, lar: lar.clone(), app: lar.clone(), mcp: false, resume: None, mode: "default".into() };
    let (s, in_job) = Session::start(&spec, move |o| {
        let _ = tx.send(o);
    })
    .expect("subir o claude");
    println!("processo num job: {in_job}");
    let ids = ["init-1".to_string(), "plan-2".to_string(), "default-3".to_string()];
    s.send(proto::initialize(&ids[0]));
    s.send(proto::set_mode(&ids[1], "plan"));
    s.send(proto::set_mode(&ids[2], "default"));
    let (mut ok, mut problems) = (0, Vec::new());
    while ok < 3 {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(Out::Event(Event::Reply { request_id, ok: true, body })) if ids.contains(&request_id) => {
                ok += 1;
                if request_id == ids[0] {
                    let v = body.get("claude_code_version").and_then(|v| v.as_str()).unwrap_or("?").to_string();
                    let parsed = proto::version(&v);
                    println!("Claude Code {v} (mínimo testado {:?}): {}", proto::MIN_CLAUDE, if parsed >= Some(proto::MIN_CLAUDE) { "ok" } else { "ABAIXO DO MÍNIMO" });
                    for k in ["commands", "models", "current_permission_mode"] {
                        if body.get(k).is_none() {
                            problems.push(format!("initialize sem `{k}`"));
                        }
                    }
                    println!("comandos: {}, modelos: {}", body["commands"].as_array().map_or(0, Vec::len), body["models"].as_array().map_or(0, Vec::len));
                } else {
                    println!("{request_id}: {body}");
                }
            }
            Ok(Out::Event(Event::Reply { request_id, ok: false, body })) => problems.push(format!("{request_id} recusado: {body}")),
            Ok(Out::Event(Event::Other(k))) => println!("(evento ignorado: {k})"),
            Ok(Out::Event(_)) => {}
            Ok(Out::Exited(c)) => {
                problems.push(format!("o claude saiu antes da hora ({c:?})"));
                break;
            }
            Err(_) => {
                problems.push("sem resposta em 60 s".into());
                break;
            }
        }
    }
    s.kill();
    let _ = std::fs::remove_dir_all(&lar);
    if problems.is_empty() {
        println!("protocolo OK");
    } else {
        println!("PROBLEMAS:\n- {}", problems.join("\n- "));
        std::process::exit(1);
    }
}
