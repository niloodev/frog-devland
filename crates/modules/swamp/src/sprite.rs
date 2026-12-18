//! Sprites de texto do Wooglet: formato legível em diff, fonte única do app e da página das rodadas.
//!
//! ```text
//! # comentário
//! sprite rosto-a            id do conjunto (1 por arquivo)
//! name Emergindo            nome legível
//! note texto livre          nota de design (pode repetir)
//! paint e ▄▀█               papel padrão destes glifos quando o quadro não tem máscara
//! anim idle fps=4 loop      animação: fps padrão e se repete
//! frame dur=120             quadro (dur em ms; sem dur = 1000/fps)
//! | ▄█▀▀▄  ▄█▀▀▄            linha da arte (tudo depois do `|`)
//! : eeeee  eeeee            máscara de papéis (opcional): a n-ésima vale para a n-ésima linha da arte
//! ; ..p..                    máscara de fundo (opcional): papel da metade vazia de um `▀`/`▄`
//!                           (a cor de fundo do terminal, para 2 cores numa célula)
//! ```
//! Linhas curtas são completadas com espaço; todos os quadros do conjunto têm o mesmo tamanho.

use std::collections::HashSet;
use std::sync::Arc;
use unicode_width::UnicodeWidthChar;

/// Papel de cor de uma célula; a UI resolve cada um pelo tema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Célula vazia (transparente).
    Empty,
    Body,
    Eyes,
    Mouth,
    Cheek,
    Effect,
    Water,
    Accent,
    /// Pupila: tinta escura fixa nos dois temas (um furo leria como brilho no claro).
    Pupil,
    /// Linha d'água / cursor da marca: neutra; acende no destaque só com o sapo ativo.
    Line,
    /// A vitória-régia verde (até a R5; o Palco usa `Lily`).
    Leaf,
    /// Cílios e delineado (rímel): legíveis nos dois temas.
    Lash,
    /// Vermelho: batom, esmalte, veia de raiva.
    Lipstick,
    /// Sombra do corpo (feltro).
    Shade,
    /// Luz do corpo.
    Light,
    /// Barriga e queixo claro.
    Belly,
    /// Interior da boca (fantoche aberto).
    Inside,
    /// Língua.
    Tongue,
    /// Vitória-régia rosa.
    Lily,
    /// Sombra e parede da borda da vitória-régia rosa.
    LilyShade,
    /// Traço claro da água (reflexo).
    Glint,
    /// Luz e nervuras da vitória-régia rosa.
    LilyLight,
    /// Lágrima e suor (azul-água, fixo: não segue o destaque).
    Tear,
}

impl Role {
    fn from_mask(c: char) -> Option<Role> {
        Some(match c {
            '.' | ' ' => Role::Empty,
            'b' => Role::Body,
            'e' => Role::Eyes,
            'm' => Role::Mouth,
            'c' => Role::Cheek,
            'f' => Role::Effect,
            'w' => Role::Water,
            'a' => Role::Accent,
            'p' => Role::Pupil,
            'l' => Role::Line,
            'v' => Role::Leaf,
            'k' => Role::Lash,
            'r' => Role::Lipstick,
            'd' => Role::Shade,
            'h' => Role::Light,
            'u' => Role::Belly,
            'i' => Role::Inside,
            't' => Role::Tongue,
            'o' => Role::Lily,
            'q' => Role::LilyShade,
            'y' => Role::Glint,
            'j' => Role::LilyLight,
            'x' => Role::Tear,
            _ => return None,
        })
    }

    /// Letra curta do papel (a mesma da máscara).
    pub fn code(self) -> char {
        match self {
            Role::Empty => '.',
            Role::Body => 'b',
            Role::Eyes => 'e',
            Role::Mouth => 'm',
            Role::Cheek => 'c',
            Role::Effect => 'f',
            Role::Water => 'w',
            Role::Accent => 'a',
            Role::Pupil => 'p',
            Role::Line => 'l',
            Role::Leaf => 'v',
            Role::Lash => 'k',
            Role::Lipstick => 'r',
            Role::Shade => 'd',
            Role::Light => 'h',
            Role::Belly => 'u',
            Role::Inside => 'i',
            Role::Tongue => 't',
            Role::Lily => 'o',
            Role::LilyShade => 'q',
            Role::Glint => 'y',
            Role::LilyLight => 'j',
            Role::Tear => 'x',
        }
    }
}

/// A grade de um quadro: linhas de (glifo, papel).
pub type Grid = Vec<Vec<(char, Role)>>;

/// Um quadro: grade `h × w` de (glifo, papel), o papel do fundo de cada célula e quanto tempo
/// fica na tela. As grades são compartilhadas (`Arc`): quadros iguais em animações diferentes (o
/// sprite repete muito, ex. a respiração) ocupam a memória uma vez só.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub dur_ms: u32,
    pub rows: Arc<Grid>,
    /// Papel da metade vazia de `▀`/`▄` (`Empty` = transparente).
    pub bg: Arc<Vec<Vec<Role>>>,
}

#[derive(Debug, Clone, PartialEq)]
/// Uma animação: nome, se repete e os quadros.
pub struct Anim {
    pub name: String,
    pub looped: bool,
    pub frames: Vec<Frame>,
    /// Duração de cada quadro (ms), à parte para a máquina de estados.
    pub durations: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
/// Um sprite inteiro (cabeçalho e animações).
pub struct Sprite {
    pub id: String,
    pub name: String,
    pub notes: Vec<String>,
    pub w: usize,
    pub h: usize,
    pub anims: Vec<Anim>,
}

impl Sprite {
    /// A animação pelo nome.
    pub fn anim(&self, name: &str) -> Option<&Anim> {
        self.anims.iter().find(|a| a.name == name)
    }
}

/// Erro de leitura, com a linha (1-based) do arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub msg: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "linha {}: {}", self.line, self.msg)
    }
}

/// Quadro em montagem (linhas cruas, antes de completar a largura).
struct Raw {
    line: usize,
    dur: Option<u32>,
    art: Vec<(usize, Vec<char>)>,
    mask: Vec<(usize, Vec<char>)>,
    bg: Vec<(usize, Vec<char>)>,
}

struct RawAnim {
    name: String,
    fps: u32,
    looped: bool,
    frames: Vec<Raw>,
}

fn err<T>(line: usize, msg: impl Into<String>) -> Result<T, Error> {
    Err(Error { line, msg: msg.into() })
}

/// Glifo aceito na arte: ocupa 1 coluna (nada de emoji, CJK ou largura zero).
/// A presença na Cascadia Mono é conferida num teste à parte.
pub fn glyph_ok(c: char) -> bool {
    c == ' ' || (c.width() == Some(1) && !c.is_control())
}

/// Lê o formato de texto (`|arte`, `:máscara`, `;fundo`) e valida largura, máscara e papéis.
/// A grade igual do `pool`, ou esta (que entra no pool).
fn shared<T: std::hash::Hash + Eq>(pool: &mut HashSet<Arc<T>>, v: T) -> Arc<T> {
    let v = Arc::new(v);
    if let Some(s) = pool.get(&v) {
        return s.clone();
    }
    pool.insert(v.clone());
    v
}

pub fn parse(src: &str) -> Result<Sprite, Error> {
    let (mut id, mut name, mut notes) = (None, None, Vec::new());
    let mut paint: Vec<(Role, Vec<char>)> = Vec::new();
    let mut anims: Vec<RawAnim> = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim_end_matches('\r');
        if let Some(art) = line.strip_prefix('|') {
            let Some(f) = anims.last_mut().and_then(|a| a.frames.last_mut()) else {
                return err(n, "arte fora de um `frame`");
            };
            let chars: Vec<char> = art.chars().collect();
            if let Some(c) = chars.iter().find(|c| !glyph_ok(**c)) {
                return err(n, format!("glifo {c:?} (U+{:04X}) não tem largura 1 garantida", *c as u32));
            }
            f.art.push((n, chars));
            continue;
        }
        if let Some(mask) = line.strip_prefix(':') {
            let Some(f) = anims.last_mut().and_then(|a| a.frames.last_mut()) else {
                return err(n, "máscara fora de um `frame`");
            };
            f.mask.push((n, mask.chars().collect()));
            continue;
        }
        if let Some(bg) = line.strip_prefix(';') {
            let Some(f) = anims.last_mut().and_then(|a| a.frames.last_mut()) else {
                return err(n, "máscara de fundo fora de um `frame`");
            };
            f.bg.push((n, bg.chars().collect()));
            continue;
        }
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let (key, rest) = t.split_once(' ').unwrap_or((t, ""));
        let rest = rest.trim();
        match key {
            "sprite" => id = Some(rest.to_string()),
            "name" => name = Some(rest.to_string()),
            "note" => notes.push(rest.to_string()),
            "paint" => {
                let mut cs = rest.chars();
                let role = cs.next().and_then(Role::from_mask).filter(|r| *r != Role::Empty);
                let Some(role) = role else { return err(n, "`paint` pede um papel (b e m c f w a) e os glifos") };
                paint.push((role, cs.filter(|c| !c.is_whitespace()).collect()));
            }
            "anim" => {
                let mut parts = rest.split_whitespace();
                let Some(aname) = parts.next() else { return err(n, "`anim` sem nome") };
                let (mut fps, mut looped) = (4, false);
                for p in parts {
                    match p.split_once('=') {
                        Some(("fps", v)) => fps = v.parse().ok().filter(|v| (1..=60).contains(v)).map_or_else(|| err(n, "fps entre 1 e 60"), Ok)?,
                        None if p == "loop" => looped = true,
                        _ => return err(n, format!("opção desconhecida em `anim`: {p}")),
                    }
                }
                if anims.iter().any(|a| a.name == aname) {
                    return err(n, format!("anim `{aname}` repetida"));
                }
                anims.push(RawAnim { name: aname.to_string(), fps, looped, frames: Vec::new() });
            }
            "frame" => {
                let Some(a) = anims.last_mut() else { return err(n, "`frame` antes de `anim`") };
                let mut dur = None;
                for p in rest.split_whitespace() {
                    match p.split_once('=') {
                        Some(("dur", v)) => dur = Some(v.parse().ok().filter(|v| (16..=60_000).contains(v)).map_or_else(|| err(n, "dur entre 16 e 60000 ms"), Ok)?),
                        _ => return err(n, format!("opção desconhecida em `frame`: {p}")),
                    }
                }
                a.frames.push(Raw { line: n, dur, art: Vec::new(), mask: Vec::new(), bg: Vec::new() });
            }
            _ => return err(n, format!("linha não reconhecida: {t}")),
        }
    }
    let Some(id) = id else { return err(1, "falta `sprite <id>`") };
    if anims.is_empty() {
        return err(1, "nenhuma `anim`");
    }
    // Tamanho do conjunto: o maior quadro.
    // Grades já vistas: um quadro igual reaproveita a mesma memória.
    let mut rows_pool: HashSet<Arc<Grid>> = HashSet::new();
    let mut bg_pool: HashSet<Arc<Vec<Vec<Role>>>> = HashSet::new();
    let all = anims.iter().flat_map(|a| a.frames.iter());
    let h = all.clone().map(|f| f.art.len()).max().unwrap_or(0);
    let w = all.flat_map(|f| f.art.iter().map(|(_, l)| l.len())).max().unwrap_or(0);
    let mut out = Vec::with_capacity(anims.len());
    for a in anims {
        if a.frames.is_empty() {
            return err(1, format!("anim `{}` sem quadros", a.name));
        }
        let mut frames = Vec::with_capacity(a.frames.len());
        for f in a.frames {
            if f.art.len() != h {
                return err(f.line, format!("quadro com {} linhas; o conjunto tem {h}", f.art.len()));
            }
            if !f.mask.is_empty() && f.mask.len() != f.art.len() {
                return err(f.line, format!("máscara com {} linhas para {} de arte", f.mask.len(), f.art.len()));
            }
            if !f.bg.is_empty() && f.bg.len() != f.art.len() {
                return err(f.line, format!("máscara de fundo com {} linhas para {} de arte", f.bg.len(), f.art.len()));
            }
            let mut rows = Vec::with_capacity(h);
            let mut bgs = Vec::with_capacity(h);
            for (r, (_, art)) in f.art.iter().enumerate() {
                let mask = f.mask.get(r);
                if let Some((mn, m)) = mask
                    && m.len() > w
                {
                    return err(*mn, "máscara mais larga que a arte");
                }
                let mut row = Vec::with_capacity(w);
                for c in 0..w {
                    let g = art.get(c).copied().unwrap_or(' ');
                    let role = match mask {
                        Some((mn, m)) => {
                            let mc = m.get(c).copied().unwrap_or('.');
                            let Some(role) = Role::from_mask(mc) else { return err(*mn, format!("papel desconhecido {mc:?}")) };
                            if g == ' ' && role != Role::Empty {
                                return err(*mn, format!("papel `{mc}` em célula vazia (coluna {})", c + 1));
                            }
                            if g != ' ' && role == Role::Empty {
                                return err(*mn, format!("glifo {g:?} sem papel (coluna {})", c + 1));
                            }
                            role
                        }
                        None if g == ' ' => Role::Empty,
                        None => paint.iter().find(|(_, gs)| gs.contains(&g)).map_or(Role::Body, |(r, _)| *r),
                    };
                    row.push((g, role));
                }
                let mut bg_row = vec![Role::Empty; w];
                if let Some((bn, b)) = f.bg.get(r) {
                    for (c, bc) in b.iter().enumerate() {
                        let Some(role) = Role::from_mask(*bc) else { return err(*bn, format!("papel desconhecido {bc:?}")) };
                        let half = matches!(art.get(c), Some('▀' | '▄'));
                        if role != Role::Empty && !half {
                            return err(*bn, format!("fundo `{bc}` fora de um meio bloco (coluna {})", c + 1));
                        }
                        if c < w {
                            bg_row[c] = role;
                        }
                    }
                }
                rows.push(row);
                bgs.push(bg_row);
            }
            frames.push(Frame { dur_ms: f.dur.unwrap_or(1000 / a.fps), rows: shared(&mut rows_pool, rows), bg: shared(&mut bg_pool, bgs) });
        }
        let durations = frames.iter().map(|f: &Frame| f.dur_ms).collect();
        out.push(Anim { name: a.name, looped: a.looped, frames, durations });
    }
    Ok(Sprite { name: name.unwrap_or_else(|| id.clone()), id, notes, w, h, anims: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = "sprite t\nname Teste\nnote a\nanim idle fps=5 loop\nframe\n| ▄█\n: ee\n|(‿)\n:bmb\nframe dur=120\n| ▄█\n|( )\n";

    #[test]
    fn le_e_completa() {
        let s = parse(OK).unwrap();
        assert_eq!((s.w, s.h, s.name.as_str()), (3, 2, "Teste"));
        let a = s.anim("idle").unwrap();
        assert!(a.looped);
        assert_eq!(a.frames[0].dur_ms, 200);
        assert_eq!(a.frames[1].dur_ms, 120);
        assert_eq!(a.frames[0].rows[0][1], ('▄', Role::Eyes));
        assert_eq!(a.frames[0].rows[1][1], ('‿', Role::Mouth));
        // Sem máscara: corpo para glifo, vazio para espaço.
        assert_eq!(a.frames[1].rows[1][1], (' ', Role::Empty));
        assert_eq!(a.frames[1].rows[1][0], ('(', Role::Body));
    }

    #[test]
    fn recusa_glifo_largo() {
        let e = parse("sprite t\nanim a\nframe\n|(あ)\n").unwrap_err();
        assert_eq!(e.line, 4);
        assert!(parse("sprite t\nanim a\nframe\n|(🐸)\n").is_err());
    }

    #[test]
    fn quadros_iguais_dividem_a_memoria() {
        let s = parse("sprite t\nanim a\nframe\n| ▄█\n: ee\nframe\n| ▀▀\n: ee\nanim b\nframe dur=50\n| ▄█\n: ee\n").unwrap();
        let (a, b) = (&s.anims[0], &s.anims[1]);
        assert!(Arc::ptr_eq(&a.frames[0].rows, &b.frames[0].rows), "a mesma grade em outra animação é a mesma memória");
        assert!(Arc::ptr_eq(&a.frames[0].bg, &b.frames[0].bg));
        assert!(!Arc::ptr_eq(&a.frames[0].rows, &a.frames[1].rows), "grade diferente, memória própria");
        assert_eq!((a.frames[0].dur_ms, b.frames[0].dur_ms), (250, 50), "a duração fica em cada quadro");
    }

    #[test]
    fn recusa_mascara_incoerente() {
        assert!(parse("sprite t\nanim a\nframe\n|ab\n:b.\n").is_err(), "glifo sem papel");
        assert!(parse("sprite t\nanim a\nframe\n|a \n:bb\n").is_err(), "papel em vazio");
        assert!(parse("sprite t\nanim a\nframe\n|a\n|b\n:b\n").is_err(), "máscara curta");
        assert!(parse("sprite t\nanim a\nframe\n|a\n:z\n").is_err(), "papel desconhecido");
    }

    #[test]
    fn fundo_so_em_meio_bloco() {
        let s = parse("sprite t\nanim a\nframe\n|▀a\n:bb\n;p\n").unwrap();
        assert_eq!(s.anims[0].frames[0].bg[0], vec![Role::Pupil, Role::Empty]);
        assert!(parse("sprite t\nanim a\nframe\n|█\n;p\n").is_err());
    }

    #[test]
    fn quadros_do_mesmo_tamanho() {
        assert!(parse("sprite t\nanim a\nframe\n|a\nframe\n|a\n|b\n").is_err());
    }
}
