//! O parser contra o stream real gravado no spike (`tests/fixtures`, já sem dados pessoais).

use swamp::proto::{Event, parse};

fn events(name: &str) -> Vec<Event> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    std::fs::read_to_string(path).unwrap().lines().map(parse).collect()
}

#[test]
fn conversa_dois_turnos_com_limites() {
    let e = events("conversa.jsonl");
    assert_eq!(e.iter().filter(|e| matches!(e, Event::Result { ok: true, .. })).count(), 2);
    assert!(e.iter().any(|e| matches!(e, Event::TextDelta { .. })));
    assert!(e.iter().any(|e| matches!(e, Event::RateLimit { five_hour: Some(_), seven_day: Some(_) })));
    assert!(e.iter().any(|e| matches!(e, Event::Init { .. })));
}

#[test]
fn aprovacao_e_interrupcao() {
    let e = events("aprovacao-interromper.jsonl");
    assert!(e.iter().any(|e| matches!(e, Event::Ask(a) if a.tool == "Write")));
    let e = events("interromper.jsonl");
    assert!(e.iter().any(|e| matches!(e, Event::Result { interrupted: true, .. })));
    assert!(e.iter().any(|e| matches!(e, Event::Reply { ok: true, .. })));
}

#[test]
fn pergunta_e_plano() {
    let e = events("pergunta-plano.jsonl");
    assert!(e.iter().any(|e| matches!(e, Event::Ask(a) if a.tool == "AskUserQuestion" && a.input["questions"][0]["options"].is_array())));
    assert!(e.iter().any(|e| matches!(e, Event::Ask(a) if a.tool == "ExitPlanMode" && a.input["plan"].is_string())));
    assert!(e.iter().any(|e| matches!(e, Event::Mode(m) if m == "plan")));
}

#[test]
fn compactar_e_negado() {
    let e = events("hooks-compactar-negado.jsonl");
    assert!(e.iter().any(|e| matches!(e, Event::Compacted { before, after } if before > after)));
    assert!(e.iter().any(|e| matches!(e, Event::Denied { tool } if tool == "Write")));
}

#[test]
fn linha_estranha_nao_quebra() {
    assert!(matches!(parse("não é json"), Event::Other(_)));
    assert!(matches!(parse(r#"{"type":"algo_novo_do_futuro","x":1}"#), Event::Other(_)));
}
