//! Num processo próprio: o idioma é global e atrapalharia os testes vizinhos.
use frog_devland_i18n::{Lang, set};

#[test]
fn schemas_follow_the_language() {
    let list = |l| {
        set(l);
        serde_json::to_string(&tasks::mcp::tools()).unwrap()
    };
    let (pt, en) = (list(Lang::PtBr), list(Lang::En));
    assert!(pt.contains("Tarefa completa") && !pt.contains("Full task"));
    assert!(en.contains("Full task") && !en.chars().any(|c| "ãõçáéíóúâêô".contains(c)), "{en}");
    assert_eq!(list(Lang::Pseudo), pt, "o pseudo-idioma é só da tela");
}
