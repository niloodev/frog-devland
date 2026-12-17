//! Mock interativo da ilha Swamp Land (rodada R4): HTML autossuficiente com o Wooglet de verdade
//! (sprite gerado) e cenários do chat (aprovação, pergunta, plano, tarefas, comandos, erro, dormindo).
//!
//! `cargo run -p swamp --example island -- <sprite.txt> <saida.html> [--title T] [--notes N]
//!     [--versions "Rótulo=arquivo.html,…"] [--current arquivo.html]`

use base64::Engine;
use serde_json::{Value, json};
use swamp::sprite;

fn main() {
    let mut args = std::env::args().skip(1);
    let src = args.next().expect("sprite .txt");
    let out = args.next().expect("saída .html");
    let (mut title, mut notes, mut versions, mut current) = (String::from("Wooglet · R4 a ilha"), String::new(), String::new(), String::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--title" => title = args.next().expect("título"),
            "--notes" => notes = std::fs::read_to_string(args.next().expect("notas")).expect("ler notas"),
            "--versions" => versions = args.next().expect("versões"),
            "--current" => current = args.next().expect("atual"),
            o => panic!("opção desconhecida: {o}"),
        }
    }
    let s = sprite::parse(&std::fs::read_to_string(&src).expect("ler sprite")).unwrap_or_else(|e| panic!("{src}: {e}"));
    let anims: serde_json::Map<String, Value> = s
        .anims
        .iter()
        .map(|a| {
            let frames: Vec<Value> = a
                .frames
                .iter()
                .map(|fr| {
                    let t: Vec<String> = fr.rows.iter().map(|r| r.iter().map(|(c, _)| *c).collect()).collect();
                    let m: Vec<String> = fr.rows.iter().map(|r| r.iter().map(|(_, ro)| ro.code()).collect()).collect();
                    let b: Vec<String> = fr.bg.iter().map(|r| r.iter().map(|ro| ro.code()).collect()).collect();
                    json!({"d": fr.dur_ms, "t": t, "m": m, "b": b})
                })
                .collect();
            (a.name.clone(), json!({"loop": a.looped, "frames": frames}))
        })
        .collect();
    let sprite = json!({"w": s.w, "h": s.h, "anims": anims});
    let font = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf").expect("Cascadia Mono");
    let font64 = base64::engine::general_purpose::STANDARD.encode(font);
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let html = include_str!("island.html")
        .replace("__FONT__", &font64)
        .replace("__TITLE__", &esc(&title))
        .replace("__NOTES__", &esc(&notes))
        .replace("__VERSIONS__", &nav(&versions, &current))
        .replace("__SPRITE__", &sprite.to_string().replace("</", "<\\/"));
    std::fs::write(&out, html).expect("gravar html");
    println!("{out}");
}

/// Links entre as versões da rodada (cada versão é um arquivo do mesmo artifact).
fn nav(versions: &str, current: &str) -> String {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    versions
        .split(',')
        .filter_map(|v| v.split_once('='))
        .map(|(label, file)| {
            let cur = if file == current { r#" aria-current="page""# } else { "" };
            format!(r#"<a href="{}"{cur}>{}</a>"#, esc(file), esc(label))
        })
        .collect()
}
