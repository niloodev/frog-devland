//! Página das rodadas do Wooglet: lê versões de sprites e gera um HTML autossuficiente
//! (Cascadia Mono embutida, canvas, claro/escuro, 1×/2×, ocioso sorteado, notas dos críticos).
//!
//! ```text
//! cargo run -p swamp --example preview -- <saida.html> --title T [--blind]
//!     --v "<rótulo>" <pasta> [--notes notas.json] [--sheet a,b,c]   (repita por versão, da mais antiga à
//!     mais nova; `--sheet` limita a folha a essas animações, nessa ordem)
//! ```
//! `notas.json`: `{"intro": "...", "sprites": {"<id>": {"score": "8,1", "text": "..."}}}`.
//! `--blind`: sem nomes, notas e ids (para o crítico às cegas); os conjuntos viram letras.

use base64::Engine;
use serde_json::{Value, json};
use std::path::PathBuf;
use swamp::sprite;

struct Version {
    label: String,
    dir: PathBuf,
    notes: Value,
    /// Só estas animações na folha (vazio = todas).
    sheet: Vec<String>,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().expect("arquivo de saída"));
    let (mut title, mut blind, mut versions) = (String::from("Wooglet"), false, Vec::<Version>::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--title" => title = args.next().expect("título"),
            "--blind" => blind = true,
            "--v" => {
                let label = args.next().expect("rótulo da versão");
                let dir = PathBuf::from(args.next().expect("pasta da versão"));
                versions.push(Version { label, dir, notes: Value::Null, sheet: Vec::new() });
            }
            "--notes" => {
                let p = args.next().expect("notas.json");
                let v = versions.last_mut().expect("--notes depois de --v");
                v.notes = serde_json::from_str(&std::fs::read_to_string(p).expect("ler notas")).expect("notas.json válido");
            }
            "--sheet" => {
                let v = versions.last_mut().expect("--sheet depois de --v");
                v.sheet = args.next().expect("lista").split(',').map(str::to_string).collect();
            }
            o => panic!("opção desconhecida: {o}"),
        }
    }
    assert!(!versions.is_empty(), "nenhuma --v");
    let vers: Vec<Value> = versions.iter().map(|v| version(v, blind)).collect();
    let font = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf").expect("Cascadia Mono");
    let font64 = base64::engine::general_purpose::STANDARD.encode(font);
    let data = json!({"title": title, "blind": blind, "versions": vers});
    let html = TEMPLATE.replace("__FONT__", &font64).replace("__TITLE__", &html_escape(&title)).replace("__DATA__", &data.to_string().replace("</", "<\\/"));
    std::fs::write(&out, html).expect("gravar html");
    println!("{} ({} versões)", out.display(), versions.len());
}

fn version(v: &Version, blind: bool) -> Value {
    let mut files: Vec<_> = std::fs::read_dir(&v.dir).expect("ler pasta").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    files.sort();
    let mut sprites = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let src = std::fs::read_to_string(f).expect("ler sprite");
        let s = sprite::parse(&src).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let anims: Vec<Value> = s
            .anims
            .iter()
            .map(|a| {
                let frames: Vec<Value> = a
                    .frames
                    .iter()
                    .map(|fr| {
                        let text: Vec<String> = fr.rows.iter().map(|r| r.iter().map(|(c, _)| *c).collect()).collect();
                        let mask: Vec<String> = fr.rows.iter().map(|r| r.iter().map(|(_, ro)| ro.code()).collect()).collect();
                        let bg: Vec<String> = fr.bg.iter().map(|r| r.iter().map(|ro| ro.code()).collect()).collect();
                        json!({"d": fr.dur_ms, "t": text, "m": mask, "b": bg})
                    })
                    .collect();
                json!({"name": a.name, "loop": a.looped, "frames": frames})
            })
            .collect();
        let letter = char::from(b'A' + i as u8).to_string();
        let note = v.notes.get("sprites").and_then(|n| n.get(&s.id)).cloned().unwrap_or(Value::Null);
        sprites.push(if blind {
            json!({"id": letter, "name": format!("Conceito {letter}"), "notes": [], "w": s.w, "h": s.h, "anims": anims, "critic": Value::Null})
        } else {
            json!({"id": s.id, "name": s.name, "notes": s.notes, "w": s.w, "h": s.h, "anims": anims, "critic": note})
        });
    }
    let intro = if blind { Value::Null } else { v.notes.get("intro").cloned().unwrap_or(Value::Null) };
    json!({"label": v.label, "intro": intro, "sprites": sprites, "sheet": v.sheet})
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

const TEMPLATE: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<meta name="claude:search" content="Página de revisão de conceitos de um mascote: um sapinho em pixel art (desenhado em meio bloco), animado em canvas. Cada versão da rodada (protótipo e depois de cada crítica) fica guardada e mostra os conceitos piscando e olhando de lado, com notas de design. Dá para alternar tema claro e escuro, tamanho e a cor do sapo.">
<style>
@font-face { font-family: "Cascadia Mono Embed"; src: url(data:font/ttf;base64,__FONT__) format("truetype"); }
:root { --bg:#202020; --card:#171717; --stroke:rgba(255,255,255,.08); --text:#fff; --text2:rgba(255,255,255,.786); --text3:rgba(255,255,255,.545); --accent:#99ebff; }
body.light { --bg:#f3f3f3; --card:#fbfbfb; --stroke:rgba(0,0,0,.08); --text:rgba(0,0,0,.894); --text2:rgba(0,0,0,.62); --text3:rgba(0,0,0,.56); --accent:#005a9e; }
* { box-sizing: border-box; min-width: 0; }
body { margin:0; background:var(--bg); color:var(--text); font:15px/1.5 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; }
header { position:sticky; top:0; z-index:2; background:var(--bg); border-bottom:1px solid var(--stroke); padding:12px 16px; display:flex; flex-wrap:wrap; gap:8px 12px; align-items:center; }
h1 { font-size:20px; font-weight:600; margin:0; flex:1 1 100%; }
.seg { display:inline-flex; flex-wrap:wrap; border:1px solid var(--stroke); border-radius:4px; overflow:hidden; }
.seg button { font:inherit; font-size:13px; color:var(--text2); background:transparent; border:0; padding:6px 10px; min-height:36px; cursor:pointer; }
.seg button[aria-pressed=true] { background:var(--stroke); color:var(--text); font-weight:600; }
button:focus-visible { outline:2px solid var(--accent); outline-offset:-2px; }
.versions { flex:1 1 100%; display:flex; gap:6px; overflow-x:auto; padding-bottom:2px; }
.versions button { flex:none; font:inherit; font-size:13px; color:var(--text2); background:transparent; border:1px solid var(--stroke); border-radius:16px; padding:6px 12px; min-height:36px; cursor:pointer; }
.versions button[aria-pressed=true] { color:var(--text); border-color:var(--accent); font-weight:600; }
main { padding:16px; display:grid; gap:12px; grid-template-columns:repeat(auto-fill,minmax(min(300px,100%),1fr)); max-width:1240px; margin:0 auto; }
.intro { grid-column:1/-1; color:var(--text2); max-width:75ch; margin:0; white-space:pre-line; }
.card { background:var(--card); border:1px solid var(--stroke); border-radius:8px; padding:16px; display:flex; flex-direction:column; gap:10px; }
.card h2 { font-size:15px; font-weight:600; margin:0; display:flex; justify-content:space-between; gap:8px; }
.card h2 small { font-weight:400; color:var(--text3); font-family:"Cascadia Mono Embed",monospace; font-size:12px; }
.stage { display:flex; align-items:center; justify-content:center; min-height:140px; }
.anims { display:flex; flex-wrap:wrap; gap:6px; }
.anims button { font:inherit; font-size:12px; color:var(--text2); background:transparent; border:1px solid var(--stroke); border-radius:4px; padding:4px 8px; min-height:32px; cursor:pointer; }
.anims button[aria-pressed=true] { color:var(--text); border-color:var(--accent); }
ul { margin:0; padding-left:18px; color:var(--text2); font-size:13px; }
.sheet { display:grid; grid-template-columns:repeat(auto-fill,minmax(min(220px,100%),1fr)); gap:8px; }
.tile canvas { max-width:100%; height:auto !important; }
.tile { border:1px solid var(--stroke); border-radius:6px; padding:8px 4px 6px; display:flex; flex-direction:column; align-items:center; gap:4px; font-size:12px; color:var(--text2); }
.critic { border-top:1px solid var(--stroke); padding-top:8px; font-size:13px; color:var(--text2); }
.critic b { color:var(--text); }
@media (prefers-reduced-motion: reduce) { * { transition:none !important; } }
</style>
</head>
<body>
<header>
  <h1>__TITLE__</h1>
  <div class="versions" id="versions" role="group" aria-label="Versão"></div>
  <span class="seg" role="group" aria-label="Tema"><button data-theme="dark" aria-pressed="true">Escuro</button><button data-theme="light" aria-pressed="false">Claro</button></span>
  <span class="seg" role="group" aria-label="Tamanho"><button data-scale="1" aria-pressed="true">1×</button><button data-scale="2" aria-pressed="false">2×</button></span>
  <span class="seg" role="group" aria-label="Ritmo do ocioso"><button data-pace="1" aria-pressed="true">Ritmo real</button><button data-pace="4" aria-pressed="false">4× mais rápido</button></span>
</header>
<main id="main"></main>
<script>
{
const DATA = __DATA__;
const GREEN = ["#4ee98a", "#3f9a62"], BLUE = ["#99ebff", "#005a9e"];
const state = { light:false, scale:1, frog:"brand", pace:1, v:DATA.versions.length - 1 };
const FONT_PX = 14;
let reduce = matchMedia("(prefers-reduced-motion: reduce)");
let cellW = 8.4, cellH = 16.8;
function colors() {
  const css = getComputedStyle(document.body), t = state.light ? 1 : 0;
  const frog = state.frog === "brand" ? GREEN[t] : BLUE[t];
  const ink = state.light ? "#1b1f1c" : "#0d100e";
  return { b: frog, e: frog, m: ink, p: ink, c: state.light ? "#d9668a" : "#f4a3b5", f: BLUE[t], a: BLUE[t],
    w: state.light ? "#8a95a3" : "#2f3640", l: state.light ? "#8a95a3" : "#47505c", v: state.light ? "#5e9a70" : "#2c6a45",
    k: state.light ? "#1b1f1c" : "#e9ddff", r: state.light ? "#d0103a" : "#ff4d7a",
    d: state.light ? "#257042" : "#23945a", h: state.light ? "#6cc48c" : "#b5f9cf", u: state.light ? "#9ccc7c" : "#d4f2b4",
    i: state.light ? "#5a1830" : "#4a1530", t: state.light ? "#e0507a" : "#ff7096", o: state.light ? "#e27aa8" : "#f29bc0",
    q: state.light ? "#a23f72" : "#b4558a", y: state.light ? "#b9c2cc" : "#5d6878", j: state.light ? "#f2a6c6" : "#ffc4dc", x: state.light ? "#1f78c1" : "#4aa8ff" };
}
const BLOCKS = { "█":[0,0,1,1], "▀":[0,0,1,.5], "▄":[0,.5,1,.5], "▌":[0,0,.5,1], "▐":[.5,0,.5,1] };
const REST = { "▀":[0,.5,1,.5], "▄":[0,0,1,.5] };
function draw(cv, sp, fr) {
  const s = state.scale, dpr = window.devicePixelRatio || 1, k = dpr * s;
  const W = Math.ceil(sp.w * cellW * s), H = Math.ceil(sp.h * cellH * s);
  if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); cv.style.width = W + "px"; cv.style.height = H + "px"; }
  const g = cv.getContext("2d"); g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, cv.width, cv.height);
  g.font = (FONT_PX * k) + 'px "Cascadia Mono Embed"'; g.textBaseline = "middle"; g.textAlign = "center";
  const col = colors(), X = v => Math.round(v * cellW * k), Y = v => Math.round(v * cellH * k);
  const rect = (x, y, b) => { const x0 = X(x + b[0]), y0 = Y(y + b[1]); g.fillRect(x0, y0, X(x + b[0] + b[2]) - x0, Y(y + b[1] + b[3]) - y0); };
  fr.t.forEach((row, y) => { [...row].forEach((ch, x) => {
    const role = fr.m[y][x]; if (ch === " " || role === ".") return;
    const under = fr.b && fr.b[y] ? fr.b[y][x] : ".";
    if (under && under !== "." && REST[ch]) { g.fillStyle = col[under]; rect(x, y, REST[ch]); }
    g.fillStyle = col[role] || col.b;
    const bl = BLOCKS[ch];
    if (bl) rect(x, y, bl); else g.fillText(ch, (x + .5) * cellW * k, (y + .5) * cellH * k + k);
  }); });
}
const rnd = (a, b) => a + Math.random() * (b - a);
// Ocioso sorteado (crítico de movimento, R1): piscar 3 a 9 s (110 ms), dupla em 12%;
// olhar 20 a 60 s com cooldown de 15 s, hold 700 a 1600 ms, piscar na volta em 30%.
function idle(p) {
  const pose = n => p.sp.anims.find(a => a.name === "eye-" + n);
  const open = pose("open"), closed = pose("closed");
  const sides = ["left", "right"].map(pose).filter(Boolean);
  let nextLook = performance.now() + rnd(20000, 60000) / state.pace;
  const show = a => draw(p.cv, p.sp, a.frames[0]);
  const seq = (steps, done) => { if (!steps.length) return done(); const [a, ms] = steps[0]; show(a); p.timer = setTimeout(() => seq(steps.slice(1), done), ms / (a === open ? state.pace : 1)); };
  const loop = () => {
    show(open);
    if (reduce.matches) return;
    const now = performance.now();
    if (sides.length && now >= nextLook) {
      const side = sides[Math.floor(Math.random() * sides.length)];
      const back = Math.random() < .3 ? [[closed, 100]] : [];
      nextLook = now + Math.max(15000, rnd(20000, 60000)) / state.pace;
      p.timer = setTimeout(() => seq([[side, rnd(700, 1600)], ...back, [open, 0]], loop), rnd(1500, 3000) / state.pace);
      return;
    }
    const blink = Math.random() < .12 ? [[closed, 100], [open, 90], [closed, 100]] : [[closed, 110]];
    p.timer = setTimeout(() => seq([...blink, [open, 0]], loop), rnd(3000, 9000) / state.pace);
  };
  loop();
}
const players = [];
function player(cv, sp) {
  const p = { cv, sp, timer: 0, mode: null };
  const hasIdle = sp.anims.some(a => a.name === "eye-open") && sp.anims.some(a => a.name === "eye-closed");
  p.play = (a) => {
    clearTimeout(p.timer); p.mode = a;
    if (a === "idle") return idle(p);
    // Movimento reduzido: corte seco para a pose final (sem quadros intermediários).
    if (reduce.matches && !a.loop) { draw(p.cv, p.sp, a.frames[a.frames.length - 1]); return; }
    let i = 0;
    const step = () => { const fr = a.frames[i]; draw(p.cv, p.sp, fr); if (reduce.matches) return;
      const last = i === a.frames.length - 1;
      if (last && !a.loop) { if (p.tile) { p.timer = setTimeout(() => p.play(a), fr.d + 1800); return; } p.timer = setTimeout(() => p.play(hasIdle ? "idle" : sp.anims[0]), fr.d); return; }
      p.timer = setTimeout(() => { i = (i + 1) % a.frames.length; step(); }, fr.d); };
    step();
  };
  p.start = () => p.play(hasIdle ? "idle" : sp.anims[0]);
  p.stop = () => clearTimeout(p.timer);
  p.hasIdle = hasIdle;
  return p;
}
function el(tag, props, ...kids) { const e = Object.assign(document.createElement(tag), props); kids.forEach(k => k != null && e.append(k)); return e; }
function render() {
  players.splice(0).forEach(p => p.stop());
  const main = document.getElementById("main"); main.textContent = "";
  const ver = DATA.versions[state.v];
  if (ver.intro) main.append(el("p", { className: "intro", textContent: ver.intro }));
  for (const sp of ver.sprites) {
    const cv = el("canvas", { role: "img" }); cv.setAttribute("aria-label", sp.name);
    const p = player(cv, sp); players.push(p);
    const anims = el("div", { className: "anims" });
    const choices = (p.hasIdle ? [["ocioso", "idle"]] : []).concat(sp.anims.filter(a => !(p.hasIdle && a.name.startsWith("eye-"))).map(a => [a.name, a]));
    choices.forEach(([label, a], k) => { const b = el("button", { textContent: label, type: "button" }); b.setAttribute("aria-pressed", k === 0); b.onclick = () => { anims.querySelectorAll("button").forEach(x => x.setAttribute("aria-pressed", x === b)); p.play(a); }; anims.append(b); });
    const notes = sp.notes.length ? el("ul", {}, ...sp.notes.map(n => el("li", { textContent: n }))) : null;
    let critic = null;
    if (sp.critic) { critic = el("div", { className: "critic" }); critic.append(el("b", { textContent: "Críticos" + (sp.critic.score ? " · " + sp.critic.score : "") + ": " })); critic.append(document.createTextNode(sp.critic.text || "")); }
    main.append(el("section", { className: "card" }, el("h2", {}, sp.name, el("small", { textContent: DATA.blind ? "" : sp.w + "×" + sp.h })), el("div", { className: "stage" }, cv), choices.length > 1 ? anims : null, notes, critic));
    p.start();
    const only = ver.sheet && ver.sheet.length ? ver.sheet : null;
    const many = sp.anims.filter(a => !a.name.startsWith("eye-") && (!only || only.includes(a.name)));
    if (only) many.sort((a, b) => only.indexOf(a.name) - only.indexOf(b.name));
    if (many.length > 4 || only) {
      const sheet = el("div", { className: "sheet" });
      many.forEach((a, k) => {
        const c = el("canvas", { role: "img" }); c.setAttribute("aria-label", DATA.blind ? "Expressão " + (k + 1) : a.name);
        const q = player(c, sp); q.tile = true; players.push(q);
        const tile = el("div", { className: "tile" }, c, el("span", { textContent: DATA.blind ? String(k + 1) : a.name }));
        tile.onclick = () => q.play(a); sheet.append(tile);
        q.play(a); q.mode = a; q.start = () => q.play(a);
      });
      main.append(el("section", { className: "card", style: "grid-column:1/-1" }, el("h2", {}, DATA.blind ? "Folha" : "Folha de expressões · " + sp.name), sheet));
    }
  }
}
function versions() {
  const box = document.getElementById("versions");
  DATA.versions.forEach((v, i) => { const b = el("button", { type: "button", textContent: v.label }); b.dataset.v = i; b.onclick = () => { location.hash = "v" + i; }; box.append(b); });
  const pick = () => { const m = /^#v(\d+)$/.exec(location.hash); state.v = m && DATA.versions[+m[1]] ? +m[1] : DATA.versions.length - 1;
    box.querySelectorAll("button").forEach(b => b.setAttribute("aria-pressed", +b.dataset.v === state.v)); render(); };
  addEventListener("hashchange", pick); pick();
}
function bind(attr, key, conv, restart) {
  document.querySelectorAll("[data-" + attr + "]").forEach(b => b.onclick = () => {
    document.querySelectorAll("[data-" + attr + "]").forEach(x => x.setAttribute("aria-pressed", x === b));
    state[key] = conv(b.dataset[attr]); document.body.classList.toggle("light", state.light);
    players.forEach(p => restart ? p.start() : p.play(p.mode));
  });
}
bind("theme", "light", v => v === "light"); bind("scale", "scale", Number); bind("pace", "pace", Number, true);
reduce.addEventListener("change", () => players.forEach(p => p.start()));
document.addEventListener("visibilitychange", () => players.forEach(p => document.hidden ? p.stop() : p.start()));
document.fonts.load(FONT_PX + 'px "Cascadia Mono Embed"').then(() => {
  const g = document.createElement("canvas").getContext("2d"); g.font = FONT_PX + 'px "Cascadia Mono Embed"';
  cellW = g.measureText("M").width; cellH = cellW * 2;
  if (document.documentElement.dataset.theme === "light") document.querySelector("[data-theme=light]").click();
  versions();
});
}
</script>
</body>
</html>
"##;
