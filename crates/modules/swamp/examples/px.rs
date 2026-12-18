//! Converte um desenho em grade de pixels (`.px`) para um sprite de texto em meio bloco (`▀ ▄ █`).
//! Cada célula de texto junta 2 pixels de altura; as duas metades têm que ter o mesmo papel.
//!
//! `cargo run -p swamp --example px -- <entrada.px> <saida.txt>`
//!
//! ```text
//! sprite id / name N / note ...      copiados para o sprite
//! eye <variante>                     3 linhas de 5 pixels do olho (G = corpo, E = olho, . = buraco)
//! grid [nome] ... end               o desenho (sem nome = `base`); `11111`, `22222`, `33333` = linhas
//!                                    do olho (pode haver várias grades: uma por expressão)
//!                                    (1ª ocorrência = olho esquerdo, 2ª = direito)
//! anim nome [fps=N] [loop]           copiado
//! frame dur=N [grid=g] eye=v [eyeL=v eyeR=v]  quadro: a grade com os olhos na variante
//! ```
//! Para cada variante de olho também sai uma pose `anim eye-<variante>` (1 quadro, na grade
//! `base`): `eye-open` é o ocioso no movimento reduzido. Pixels: `.` vazio, `G` corpo, `E` olho, `M` boca, `C` bochecha,
//! `W` água, `F` efeito, `A` destaque, `P` pupila, `B` boca (tinta escura), `L` linha d'água, `V` vitória-régia, `K` cílios, `R` batom e esmalte,
//! `D` sombra, `H` luz, `U` barriga, `I` interior da boca, `T` língua, `O` vitória-régia rosa, `Q` sombra da folha rosa, `Y` reflexo na água, `J` luz da folha rosa, `X` lágrima e suor.
//! Célula com dois papéis vira `▀` com o de baixo na máscara de fundo (`;`).

use std::collections::BTreeMap;

fn role(c: char) -> Option<char> {
    Some(match c {
        '.' => '.',
        'G' => 'b',
        'E' => 'e',
        'M' => 'm',
        'C' => 'c',
        'W' => 'w',
        'F' => 'f',
        'A' => 'a',
        'P' => 'p',
        'B' => 'm',
        'L' => 'l',
        'V' => 'v',
        'K' => 'k',
        'R' => 'r',
        'D' => 'd',
        'H' => 'h',
        'U' => 'u',
        'I' => 'i',
        'T' => 't',
        'O' => 'o',
        'Q' => 'q',
        'Y' => 'y',
        'J' => 'j',
        'X' => 'x',
        _ => return None,
    })
}

/// Desenha a grade com os olhos `l`/`r` e devolve as linhas `|arte` / `:máscara` / `;fundo`.
fn render(input: &str, grid: &[String], l: &[String], r: &[String]) -> String {
    let px: Vec<Vec<char>> = grid
        .iter()
        .map(|row| {
            let mut s = row.clone();
            for (k, (lr, rr)) in l.iter().zip(r).enumerate() {
                let ph = char::from(b'1' + k as u8).to_string().repeat(5);
                s = s.replacen(&ph, lr, 1).replacen(&ph, rr, 1);
            }
            s.chars().collect()
        })
        .collect();
    let w = px.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = String::new();
    for y in (0..px.len()).step_by(2) {
        let (mut art, mut mask, mut bg) = (String::from("|"), String::from(":"), String::from(";"));
        for x in 0..w {
            let top = role(px[y].get(x).copied().unwrap_or('.')).unwrap_or_else(|| panic!("{input}: pixel desconhecido na linha {y}"));
            let bot = px.get(y + 1).and_then(|row| row.get(x).copied()).map_or('.', |c| role(c).expect("pixel desconhecido"));
            let (g, ro, under) = match (top, bot) {
                ('.', '.') => (' ', '.', '.'),
                (t, '.') => ('▀', t, '.'),
                ('.', b) => ('▄', b, '.'),
                (t, b) if t == b => ('█', t, '.'),
                (t, b) => ('▀', t, b),
            };
            art.push(g);
            mask.push(ro);
            bg.push(under);
        }
        out.push_str(&format!("{}\n{}\n", art.trim_end(), mask.trim_end_matches('.')));
        if bg.len() > 1 && bg.chars().any(|c| c != '.' && c != ';') {
            out.push_str(&format!("{}\n", bg.trim_end_matches('.')));
        } else {
            out.push_str(";\n");
        }
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("entrada .px");
    let output = args.next().expect("saida .txt");
    let src = std::fs::read_to_string(&input).expect("ler .px");
    let mut out = String::from("# Gerado de um desenho em pixels (examples/px.rs); edite o .px e gere de novo.\n");
    let mut eyes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut grids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut lines = src.lines().map(|l| l.trim_end_matches('\r'));
    let eye = |eyes: &BTreeMap<String, Vec<String>>, v: &str| eyes.get(v).unwrap_or_else(|| panic!("olho {v} não definido")).clone();
    while let Some(l) = lines.next() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let (k, rest) = t.split_once(' ').unwrap_or((t, ""));
        match k {
            "sprite" | "name" | "note" | "anim" => out.push_str(&format!("{t}\n")),
            "eye" => {
                let rows: Vec<String> = (0..3).map(|_| lines.next().expect("3 linhas de olho").trim().to_string()).collect();
                assert!(rows.iter().all(|r| r.chars().count() == 5), "olho {rest}: 5 pixels por linha");
                eyes.insert(rest.to_string(), rows);
            }
            "grid" => {
                let name = if rest.is_empty() { "base" } else { rest };
                let mut g = Vec::new();
                for l in lines.by_ref() {
                    if l.trim() == "end" {
                        break;
                    }
                    g.push(l.trim().to_string());
                }
                grids.insert(name.to_string(), g);
            }
            "frame" => {
                let (mut dur, mut both, mut l, mut r, mut gname) = (String::new(), "open".to_string(), None, None, "base".to_string());
                for p in rest.split_whitespace() {
                    match p.split_once('=') {
                        Some(("dur", v)) => dur = format!(" dur={v}"),
                        Some(("eye", v)) => both = v.to_string(),
                        Some(("eyeL", v)) => l = Some(v.to_string()),
                        Some(("eyeR", v)) => r = Some(v.to_string()),
                        Some(("grid", v)) => gname = v.to_string(),
                        _ => panic!("opção de frame: {p}"),
                    }
                }
                let (l, r) = (eye(&eyes, l.as_deref().unwrap_or(&both)), eye(&eyes, r.as_deref().unwrap_or(&both)));
                let grid = grids.get(&gname).unwrap_or_else(|| panic!("grade {gname} não definida"));
                out.push_str(&format!("frame{dur}\n{}", render(&input, grid, &l, &r)));
            }
            _ => panic!("linha desconhecida: {t}"),
        }
    }
    if let Some(base) = grids.get("base") {
        for (v, e) in &eyes {
            out.push_str(&format!("anim eye-{v}\nframe\n{}", render(&input, base, e, e)));
        }
    }
    std::fs::write(&output, out).expect("gravar sprite");
    println!("{output}");
}
