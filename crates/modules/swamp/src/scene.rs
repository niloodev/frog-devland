//! A cena do pântano: o quadro atual do Wooglet em retângulos de pixel inteiro (sem fresta entre células)
//! e os tracinhos da água até a borda da ilha. Cache por quadro: só redesenha quando o quadro muda.

use crate::sprite::{Frame, Role};
use iced::widget::canvas::{self, Cache, Geometry};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, mouse};

/// Tamanho do pixel da cena (inteiro; DESIGN: 6).
pub const PX: f32 = 6.0;
/// Margem esquerda da cena (o recuo da ilha).
pub(crate) const LEFT: f32 = 12.0;
/// Altura da cena: 20 pixels da grade + respiro.
pub const HEIGHT: f32 = 20.0 * PX + 8.0;

/// Pântano depois do sprite (linhas de texto 7, 8 e 9: a metade de baixo de cada).
const POND: [(usize, &str); 3] = [(7, "WWW..WWWW..W"), (8, "WW..WWWW...WWW..WWWWW...WW..WWW."), (9, ".WWW...WW..WWWW...WWW...WWWW..WW")];

/// Cores de cada papel no tema atual. O corpo é sempre verde (nunca o destaque: DESIGN, Cor).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub body: Color,
    pub ink: Color,
    pub cheek: Color,
    pub effect: Color,
    pub water: Color,
    pub line: Color,
    pub leaf: Color,
    pub lash: Color,
    pub lipstick: Color,
}

fn rgb(c: u32) -> Color {
    Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl Palette {
    /// Cores fixas do sapo e da água; o efeito (bolhas, brilho) segue a cor de destaque do Windows.
    pub fn new(dark: bool, effect: Color) -> Self {
        let mut p = Self::base(dark);
        p.effect = effect;
        p
    }

    fn base(dark: bool) -> Self {
        if dark {
            Palette {
                body: rgb(0x4ee98a),
                ink: rgb(0x0d100e),
                cheek: rgb(0xf4a3b5),
                effect: rgb(0x99ebff),
                water: rgb(0x2f3640),
                line: rgb(0x47505c),
                leaf: rgb(0x2c6a45),
                lash: rgb(0xe9ddff),
                lipstick: rgb(0xff4d7a),
            }
        } else {
            Palette {
                body: rgb(0x257042),
                ink: rgb(0x1b1f1c),
                cheek: rgb(0xd9668a),
                effect: rgb(0x005a9e),
                water: Color { a: 0.6, ..rgb(0x768394) },
                line: rgb(0x8a95a3),
                leaf: rgb(0x5e9a70),
                lash: rgb(0x1b1f1c),
                lipstick: rgb(0xd0103a),
            }
        }
    }

    fn of(&self, r: Role) -> Option<Color> {
        Some(match r {
            Role::Empty => return None,
            Role::Body | Role::Eyes => self.body,
            Role::Mouth | Role::Pupil => self.ink,
            Role::Cheek => self.cheek,
            Role::Effect | Role::Accent => self.effect,
            Role::Water => self.water,
            Role::Line => self.line,
            Role::Leaf => self.leaf,
            Role::Lash => self.lash,
            Role::Lipstick => self.lipstick,
        })
    }
}

/// O programa do canvas: um quadro e as cores.
pub struct Scene<'a> {
    pub frame: &'a Frame,
    pub palette: Palette,
    pub cache: &'a Cache,
    /// Escala do monitor: as bordas das células caem em pixel físico inteiro (sem 7/8 px alternados).
    pub scale: f32,
}

/// Largura de uma célula em DIP depois do arredondamento em pixel físico (a cena e a área de clique usam a mesma).
pub fn cell_w(scale: f32) -> f32 {
    (PX * scale).round().max(1.0) / scale
}

/// Retângulo da célula `(x, y)` nas frações `(fx, fy, fw, fh)`, com bordas arredondadas por posição
/// acumulada (sem fresta).
fn cell(x: usize, y: usize, (fx, fy, fw, fh): (f32, f32, f32, f32), scale: f32) -> (Point, Size) {
    let (cw, ch) = (PX, PX * 2.0);
    // A célula em pixel físico inteiro (a 125%, 8 px em vez de 7 e 8 alternados), depois volta para DIP.
    let (pw, ph) = ((cw * scale).round().max(1.0), (ch * scale).round().max(2.0));
    let px = |v: f32| ((LEFT * scale).round() + (v * pw).round()) / scale;
    let py = |v: f32| ((4.0 * scale).round() + (v * ph).round()) / scale;
    let (x0, y0) = (px(x as f32 + fx), py(y as f32 + fy));
    (Point::new(x0, y0), Size::new(px(x as f32 + fx + fw) - x0, py(y as f32 + fy + fh) - y0))
}

fn block(g: char) -> Option<(f32, f32, f32, f32)> {
    Some(match g {
        '█' => (0.0, 0.0, 1.0, 1.0),
        '▀' => (0.0, 0.0, 1.0, 0.5),
        '▄' => (0.0, 0.5, 1.0, 0.5),
        '▌' => (0.0, 0.0, 0.5, 1.0),
        '▐' => (0.5, 0.0, 0.5, 1.0),
        _ => return None,
    })
}

impl<M> canvas::Program<M> for Scene<'_> {
    type State = ();

    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        vec![self.cache.draw(r, b.size(), |f| {
            let p = &self.palette;
            for (y, row) in self.frame.rows.iter().enumerate() {
                for (x, (g, role)) in row.iter().enumerate() {
                    let Some(shape) = block(*g) else { continue };
                    // A metade vazia de um meio bloco pode ter cor (fundo, a pupila dentro do olho).
                    if let Some(under) = self.frame.bg.get(y).and_then(|r| r.get(x)).and_then(|r| p.of(*r)) {
                        let rest = if *g == '▀' { (0.0, 0.5, 1.0, 0.5) } else { (0.0, 0.0, 1.0, 0.5) };
                        let (pt, sz) = cell(x, y, rest, self.scale);
                        f.fill_rectangle(pt, sz, under);
                    }
                    if let Some(c) = p.of(*role) {
                        let (pt, sz) = cell(x, y, shape, self.scale);
                        f.fill_rectangle(pt, sz, c);
                    }
                }
            }
            // A água continua até a borda.
            let w = self.frame.rows.first().map_or(0, Vec::len);
            let cols = ((b.width - LEFT) / cell_w(self.scale)).ceil().max(0.0) as usize;
            for (row, pat) in POND {
                for x in w..cols {
                    if pat.as_bytes()[x % pat.len()] == b'W' {
                        let (pt, sz) = cell(x, row, (0.0, 0.5, 1.0, 0.5), self.scale);
                        f.fill_rectangle(pt, sz, p.water);
                    }
                }
            }
        })]
    }
}
