//! A cena do pântano em retângulos de pixel inteiro (sem fresta entre células), em dois canvas: o sapo (o quadro
//! atual e os corações do carinho; refeito só quando o quadro muda ou um coração anda) e o lago que segue até
//! a borda da ilha (refeito só com tema, escala ou tamanho).

use crate::sprite::{Frame, Role};
use iced::widget::canvas::{self, Cache, Geometry};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, mouse};

/// Tamanho do pixel da cena (inteiro; DESIGN: 3; a sprite não muda).
pub const PX: f32 = 3.0;
/// Margem esquerda da cena (o recuo da ilha).
pub(crate) const LEFT: f32 = 12.0;

/// O lago depois do sprite, até a borda da ilha: (linha em pixel da cena, padrão que se repete). As mesmas
/// fileiras do lago do sprite (wallpaper "Noite no Nilo"): traços curtos no alto, longos embaixo.
const POND: [(usize, &str); 7] = [
    (16, "WW..WWW...WW..WWW..WW...WWW.."),
    (18, "WWW..WW...WWWW..WW..WWW...WW.."),
    (20, ".WWWW...WWW..WWWWW...WW..WWW..."),
    (22, "WWWWW...WWW....WWWWWW...WWWW..."),
    (24, "..WWWWWW....WWWW...WWWWWWW....WWW."),
    (27, "WWWWWWWW.....WWWWWW......WWWWWWWWW..."),
    (29, "...WWWWWWWWW......WWWWWWW.....WWWWWWWWWW......"),
];
/// Coração do carinho (partícula): o texto `<3` em Cascadia Mono negrito; perto de sumir, esmaecido.
const HEART: &str = "<3";
const HEART_FONT: iced::Font = iced::Font { weight: iced::font::Weight::Bold, ..crate::selectable::MONO };
/// Opacidade do coração sumindo: (escuro, claro). No claro o rosa sobre o fundo claro já tem pouco contraste.
const HEART_FADING: (f32, f32) = (0.5, 0.65);

/// Tamanho do `<3` em DIP para a célula `cell` (largura real em DIP, já arredondada: `cell_w`): 10 no pixel 3
/// a 100%, cerca de 4 células de largura, menos que o vão entre as trilhas de `mascot::HEART_TRAILS`.
fn heart_size(cell: f32) -> f32 {
    3.0 * cell + 1.0
}

/// Cores de cada papel no tema atual: um campo por `sprite::Role`, com o mesmo nome em snake_case. O corpo é
/// sempre verde (nunca o destaque: DESIGN, Cor).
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
    pub shade: Color,
    pub light: Color,
    pub belly: Color,
    pub inside: Color,
    pub tongue: Color,
    pub lily: Color,
    pub lily_shade: Color,
    pub glint: Color,
    pub lily_light: Color,
    pub tear: Color,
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
                shade: rgb(0x23945a),
                light: rgb(0xb5f9cf),
                belly: rgb(0xd4f2b4),
                inside: rgb(0x4a1530),
                tongue: rgb(0xff7096),
                lily: rgb(0xf29bc0),
                lily_shade: rgb(0xb4558a),
                glint: rgb(0x5d6878),
                lily_light: rgb(0xffc4dc),
                tear: rgb(0x4aa8ff),
            }
        } else {
            Palette {
                body: rgb(0x3f9a62),
                ink: rgb(0x1b1f1c),
                cheek: rgb(0xd9668a),
                effect: rgb(0x005a9e),
                water: rgb(0x8a95a3),
                line: rgb(0x8a95a3),
                leaf: rgb(0x5e9a70),
                lash: rgb(0x1b1f1c),
                lipstick: rgb(0xd0103a),
                shade: rgb(0x257042),
                light: rgb(0x6cc48c),
                belly: rgb(0x9ccc7c),
                inside: rgb(0x5a1830),
                tongue: rgb(0xe0507a),
                lily: rgb(0xe27aa8),
                lily_shade: rgb(0xa23f72),
                glint: rgb(0xb9c2cc),
                lily_light: rgb(0xf2a6c6),
                tear: rgb(0x1f78c1),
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
            Role::Shade => self.shade,
            Role::Light => self.light,
            Role::Belly => self.belly,
            Role::Inside => self.inside,
            Role::Tongue => self.tongue,
            Role::Lily => self.lily,
            Role::LilyShade => self.lily_shade,
            Role::Glint => self.glint,
            Role::LilyLight => self.lily_light,
            Role::Tear => self.tear,
        })
    }
}

/// Como a cena cabe na ilha: o tamanho do pixel (3, ou 2 numa ilha estreita) e quantas linhas de texto do
/// alto (o céu vazio) ficam de fora numa ilha baixa (cena compacta).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub px: f32,
    pub skip: usize,
}

impl Fit {
    /// Altura da cena em DIP (as linhas que sobram + respiro), com o arredondamento do desenho na `scale`.
    pub fn height(self, scale: f32) -> f32 {
        top(scale) + (15.0 - self.skip as f32) * row_h(self.px, scale) + 4.0
    }
}

/// O canvas do sapo: o quadro, na largura do sprite (`sprite_width`), e os corações do carinho. O cache é
/// limpo a cada quadro; o lago que continua até a borda é outro canvas (`Pond`), com cache próprio.
pub struct Scene<'a> {
    pub frame: &'a Frame,
    pub palette: Palette,
    pub cache: &'a Cache,
    /// Escala do monitor: as bordas das células caem em pixel físico inteiro (sem 7/8 px alternados).
    pub scale: f32,
    pub fit: Fit,
    /// Corações do carinho no ar: (x, y) do canto de cima à esquerda em pixel da cena e se já está sumindo.
    pub hearts: &'a [(u16, u16, bool)],
    /// Tema escuro (o coração sumindo esmaece menos no claro).
    pub dark: bool,
}

/// O lago depois do sprite (colunas `from..`), até a borda da ilha, esmaecendo para a direita e com a faixa
/// de reflexo de vez em quando. Só se refaz com tema, escala ou tamanho.
pub struct Pond<'a> {
    pub cache: &'a Cache,
    pub water: Color,
    pub glint: Color,
    pub scale: f32,
    pub fit: Fit,
    /// Coluna da cena em que este canvas começa (a largura do sprite): o padrão continua dali.
    pub from: usize,
}

/// Esmaecimento do lago estendido: opacidade na emenda e na borda direita.
const POND_FADE: (f32, f32) = (1.0, 0.2);
/// A faixa de reflexo do lago estendido: a cada `GLINT_EVERY` colunas, `GLINT_W` colunas mais claras.
const GLINT_EVERY: usize = 37;
const GLINT_W: usize = 4;

/// Largura de uma célula em DIP depois do arredondamento em pixel físico (a cena e a área de clique usam a mesma).
pub fn cell_w(px: f32, scale: f32) -> f32 {
    (px * scale).round().max(1.0) / scale
}

/// Altura em DIP de uma linha da cena (2 pixels da cena), com o mesmo arredondamento do desenho.
pub fn row_h(px: f32, scale: f32) -> f32 {
    (px * 2.0 * scale).round().max(2.0) / scale
}

/// Respiro no alto da cena (DIP), em pixel físico inteiro como o desenho.
pub fn top(scale: f32) -> f32 {
    (4.0 * scale).round() / scale
}

/// Largura em DIP do canvas do sapo com `cols` colunas (a margem e as células em pixel físico inteiro).
pub fn sprite_width(cols: usize, px: f32, scale: f32) -> f32 {
    ((LEFT * scale).round() + cols as f32 * (px * scale).round().max(1.0)) / scale
}

/// Retângulo da célula `(x, y)` nas frações `(fx, fy, fw, fh)`, a partir da margem `left` (DIP), com bordas
/// arredondadas por posição acumulada (sem fresta).
fn cell(left: f32, x: usize, y: usize, (fx, fy, fw, fh): (f32, f32, f32, f32), px_size: f32, scale: f32) -> (Point, Size) {
    let (cw, ch) = (px_size, px_size * 2.0);
    // A célula em pixel físico inteiro (a 125%, 8 px em vez de 7 e 8 alternados), depois volta para DIP.
    let (pw, ph) = ((cw * scale).round().max(1.0), (ch * scale).round().max(2.0));
    let px = |v: f32| ((left * scale).round() + (v * pw).round()) / scale;
    let py = |v: f32| ((4.0 * scale).round() + (v * ph).round()) / scale;
    let (x0, y0) = (px(x as f32 + fx), py(y as f32 + fy));
    (Point::new(x0, y0), Size::new(px(x as f32 + fx + fw) - x0, py(y as f32 + fy + fh) - y0))
}

/// Um pixel da cena (meia célula: a de cima nas linhas pares, a de baixo nas ímpares), já com o corte do alto.
fn pixel(left: f32, x: usize, y: usize, fit: Fit, scale: f32) -> Option<(Point, Size)> {
    let y = y.checked_sub(2 * fit.skip)?;
    Some(cell(left, x, y / 2, (0.0, if y.is_multiple_of(2) { 0.0 } else { 0.5 }, 1.0, 0.5), fit.px, scale))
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
            let (p, fit) = (&self.palette, self.fit);
            for (y, row) in self.frame.rows.iter().enumerate().skip(fit.skip) {
                let yy = y - fit.skip;
                for (x, (g, role)) in row.iter().enumerate() {
                    let Some(shape) = block(*g) else { continue };
                    // A metade vazia de um meio bloco pode ter cor (fundo, a pupila dentro do olho).
                    if let Some(under) = self.frame.bg.get(y).and_then(|r| r.get(x)).and_then(|r| p.of(*r)) {
                        let rest = if *g == '▀' { (0.0, 0.5, 1.0, 0.5) } else { (0.0, 0.0, 1.0, 0.5) };
                        let (pt, sz) = cell(LEFT, x, yy, rest, fit.px, self.scale);
                        f.fill_rectangle(pt, sz, under);
                    }
                    if let Some(c) = p.of(*role) {
                        let (pt, sz) = cell(LEFT, x, yy, shape, fit.px, self.scale);
                        f.fill_rectangle(pt, sz, c);
                    }
                }
            }
            // Os corações do carinho, por cima de tudo (fora do corte da cena compacta, não aparecem).
            for &(hx, hy, fading) in self.hearts {
                let Some((pt, _)) = pixel(LEFT, usize::from(hx), usize::from(hy), fit, self.scale) else { continue };
                let fade = if self.dark { HEART_FADING.0 } else { HEART_FADING.1 };
                let color = if fading { Color { a: p.cheek.a * fade, ..p.cheek } } else { p.cheek };
                // Entrelinha 1,0 e um pixel da cena acima: senão o glifo desce e encosta na 1ª fileira da água.
                let size = heart_size(cell_w(fit.px, self.scale));
                let pt = Point::new(pt.x, pt.y - row_h(fit.px, self.scale) / 2.0);
                f.fill_text(canvas::Text { content: HEART.into(), position: pt, color, size: size.into(), line_height: iced::widget::text::LineHeight::Relative(1.0), font: HEART_FONT, ..canvas::Text::default() });
            }
        })]
    }
}

impl<M> canvas::Program<M> for Pond<'_> {
    type State = ();

    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        vec![self.cache.draw(r, b.size(), |f| {
            let cols = (b.width / cell_w(self.fit.px, self.scale)).ceil().max(0.0) as usize;
            for k in 0..cols {
                let x = self.from + k;
                let glint = x % GLINT_EVERY < GLINT_W;
                let a = POND_FADE.0 + (POND_FADE.1 - POND_FADE.0) * k as f32 / cols.max(1) as f32;
                let c = if glint { self.glint } else { self.water };
                let c = Color { a: c.a * a, ..c };
                for (y, pat) in POND {
                    if pat.as_bytes()[x % pat.len()] == b'W'
                        && let Some((pt, sz)) = pixel(0.0, k, y, self.fit, self.scale)
                    {
                        f.fill_rectangle(pt, sz, c);
                    }
                }
            }
        })]
    }
}
