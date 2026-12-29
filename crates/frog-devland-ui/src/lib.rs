//! Visual Windows 11 (Fluent) para as ilhas: [`Look`] = tema da config + cores do sistema → tokens
//! (texto, cartões, botões, medidores). Toda cor/raio/tipografia de view sai daqui.
pub mod follow;
pub mod hold;
pub mod smooth;
pub mod icons;
pub mod kit;

use frog_devland_config::{Accent, Backdrop, Mode, Rgba, Theme};
use iced::widget::button::{Status, Style as ButtonStyle};
use iced::widget::{Container, Space, Text, canvas, container, text};
use iced::{Background, Border, Color, Element, Font, Length, Point, Rectangle, Renderer, mouse};

/// Cores do sistema (vindas do Windows; sRGB, alpha reto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemColors {
    /// Apps em modo escuro.
    pub dark: bool,
    /// Destaque.
    pub accent: [u8; 4],
    /// Destaque claro (preenchimento no escuro).
    pub accent_light: [u8; 4],
    /// Destaque escuro (preenchimento no claro).
    pub accent_dark: [u8; 4],
    /// "Efeitos de transparência" do Windows ligados.
    pub transparency: bool,
}

/// Tokens resolvidos (o que as views usam).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Modo escuro.
    pub dark: bool,
    /// Material de fundo já resolvido (nunca `System`).
    pub backdrop: Backdrop,
    /// Preenchimento de destaque (botão principal, barras, gráficos).
    pub accent: Color,
    /// Texto sobre [`Look::accent`].
    pub on_accent: Color,
    /// Opacidade da camada do tema sobre o material (`theme.tint`).
    pub tint: f32,
}

fn rgba(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], f32::from(c[3]) / 255.0)
}

/// Luminância relativa (WCAG) de uma cor sRGB.
fn luminance(c: Color) -> f32 {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn hex(c: u32, a: f32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}

/// Destaque padrão do Windows (azul) quando o sistema não responde.
const DEFAULT_ACCENT: SystemColors = SystemColors {
    dark: true,
    accent: [0, 120, 212, 255],
    accent_light: [153, 235, 255, 255],
    accent_dark: [0, 90, 158, 255],
    transparency: true,
};

/// Renderizador desta execução é o da CPU (sem alpha: o material fica sempre sólido).
static CPU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Marca o renderizador da execução (no boot, antes da 1ª [`Look`]).
pub fn set_cpu_renderer(on: bool) {
    CPU.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `true` se esta execução usa o tiny-skia (ver [`set_cpu_renderer`]).
pub fn cpu_renderer() -> bool {
    CPU.load(std::sync::atomic::Ordering::Relaxed)
}

impl Look {
    /// Combina a config com as cores do sistema (`None` = padrões do Windows).
    pub fn new(t: &Theme, sys: Option<SystemColors>) -> Self {
        let s = sys.unwrap_or(DEFAULT_ACCENT);
        let dark = match t.mode {
            Mode::System => s.dark,
            Mode::Dark => true,
            Mode::Light => false,
        };
        // Fluent: preenchimento de destaque = AccentLight2 no escuro, AccentDark1 no claro.
        let accent = match t.accent {
            Accent::System => rgba(if dark { s.accent_light } else { s.accent_dark }),
            Accent::Fixed(Rgba { r, g, b, .. }) => Color::from_rgb8(r, g, b),
        };
        // Fluent: sobre o destaque do sistema, texto preto no escuro (AccentLight2) e branco no claro
        // (AccentDark1). Destaque fixo: o que der mais contraste (luminância relativa WCAG).
        let on_accent = match t.accent {
            Accent::System => if dark { Color::BLACK } else { Color::WHITE },
            Accent::Fixed(_) => if luminance(accent) > 0.179 { Color::BLACK } else { Color::WHITE },
        };
        // `System`: o mesmo material da barra do Windows (Acrylic com transparência, sólido sem).
        // Na CPU (tiny-skia) a janela não tem alpha: Mica/Acrylic não aparecem e a tinta escureceria.
        let backdrop = match t.backdrop {
            _ if cpu_renderer() => Backdrop::None,
            Backdrop::System if s.transparency => Backdrop::Acrylic,
            Backdrop::System => Backdrop::None,
            b => b,
        };
        Self { dark, backdrop, accent, on_accent, tint: t.tint.clamp(0.0, 1.0) }
    }

    /// Texto principal.
    pub fn text(&self) -> Color {
        if self.dark { Color::WHITE } else { hex(0x000000, 0.894) }
    }

    /// Texto secundário (rótulos).
    pub fn text_secondary(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.786) } else { hex(0x000000, 0.62) }
    }

    /// Texto terciário (unidades, dicas).
    pub fn text_tertiary(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.545) } else { hex(0x000000, 0.56) }
    }

    /// Fundo do texto selecionado.
    pub fn selection(&self) -> Color {
        Color { a: 0.35, ..self.accent }
    }

    /// Fundo da janela: sólido sem material; com Mica/Acrylic, a mesma cor a `tint` (camada que
    /// escurece/clareia o vidro, como a barra do Windows).
    pub fn window_bg(&self) -> Color {
        let base = if self.dark { hex(0x202020, 1.0) } else { hex(0xF3F3F3, 1.0) };
        match self.backdrop {
            Backdrop::None => base,
            _ => Color { a: self.tint, ..base },
        }
    }

    /// Cartão sobre o material: no escuro, mais escuro que o fundo (rebaixado), no claro, mais claro.
    pub fn card(&self) -> Color {
        if self.dark { hex(0x000000, 0.28) } else { hex(0xFFFFFF, 0.7) }
    }

    /// Contorno de cartão: no escuro um fio claro sutil (o cartão é mais escuro que o fundo), no claro
    /// o CardStroke do Fluent.
    pub fn card_stroke(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.06) } else { hex(0x000000, 0.06) }
    }

    /// Contorno de cartão com o mouse em cima (Fluent ControlStrokeSecondary).
    pub fn card_stroke_hover(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.09) } else { hex(0x000000, 0.16) }
    }

    /// Item selecionado do controle segmentado.
    pub fn card_selected(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.10) } else { hex(0xFFFFFF, 1.0) }
    }

    /// Preenchimento de controle (botão comum): normal, hover, pressionado.
    pub fn control_fill(&self) -> [Color; 3] {
        if self.dark {
            [hex(0xFFFFFF, 0.061), hex(0xFFFFFF, 0.084), hex(0xFFFFFF, 0.033)]
        } else {
            [hex(0xFFFFFF, 0.7), hex(0xF9F9F9, 0.5), hex(0xF9F9F9, 0.3)]
        }
    }

    /// Preenchimento "sutil" (Fluent SubtleFill) de itens transparentes: hover, pressionado.
    pub fn subtle_fill(&self) -> [Color; 2] {
        if self.dark { [hex(0xFFFFFF, 0.061), hex(0xFFFFFF, 0.042)] } else { [hex(0x000000, 0.037), hex(0x000000, 0.024)] }
    }

    /// Fundo de botão de destaque desabilitado (Fluent AccentFillDisabled).
    pub fn accent_disabled(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.158) } else { hex(0x000000, 0.217) }
    }

    /// Superfície flutuante (dica, menu, barra do modo layout): Fluent AcrylicInAppFill sólido.
    pub fn flyout(&self) -> Color {
        if self.dark { hex(0x2C2C2C, 1.0) } else { hex(0xF9F9F9, 1.0) }
    }

    /// Cartão elevado (cartão de tarefa sobre a coluna): sólido, com sombra ([`Look::shadow`]).
    pub fn raised(&self) -> Color {
        if self.dark { hex(0x2C2C2C, 1.0) } else { hex(0xFFFFFF, 1.0) }
    }

    /// Sombra de elevação: curta (cartão) ou longa (flyout). Nenhuma na CPU: o tiny-skia desenha a sombra
    /// sem recorte (um cartão cortado na borda do quadro manchava o painel da tarefa); fica só o contorno.
    pub fn shadow(&self, lifted: bool) -> iced::Shadow {
        if cpu_renderer() {
            return iced::Shadow::default();
        }
        // Fluent: ~0,28 no escuro, ~0,14 no claro; levantado um pouco mais forte e mais difuso.
        let (y, blur, a) = match (lifted, self.dark) {
            (false, true) => (1.0, 2.0, 0.28),
            (false, false) => (1.0, 2.0, 0.10),
            (true, true) => (8.0, 24.0, 0.37),
            (true, false) => (8.0, 24.0, 0.18),
        };
        iced::Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, a), offset: iced::Vector::new(0.0, y), blur_radius: blur }
    }

    /// Cor de texto/bolinha do tom `i` (paleta do Notion: cinza, marrom, laranja, amarelo, verde, azul,
    /// roxo, rosa, vermelho; `i` fora = cinza).
    pub fn tone(&self, i: usize) -> Color {
        const LIGHT: [u32; 9] = [0x787774, 0x9F6B53, 0xD9730D, 0xCB912F, 0x448361, 0x337EA9, 0x9065B0, 0xC14C8A, 0xD44C47];
        const DARK: [u32; 9] = [0x9B9B9B, 0xBA856F, 0xC77D48, 0xCA9849, 0x529E72, 0x5E87C9, 0x9D68D3, 0xD15796, 0xDF5452];
        hex(if self.dark { DARK } else { LIGHT }[i.min(8)], 1.0)
    }

    /// Fundo de chip/pílula do tom `i` (texto do chip = [`Look::tone_text`]).
    pub fn tone_tag(&self, i: usize) -> Color {
        const LIGHT: [u32; 9] = [0xE3E2E0, 0xEEE0DA, 0xFADEC9, 0xFDECC8, 0xDBEDDB, 0xD3E5EF, 0xE8DEEE, 0xF5E0E9, 0xFFE2DD];
        const DARK: [u32; 9] = [0x5A5A5A, 0x603B2C, 0x854C1D, 0x89632A, 0x2B593F, 0x28456C, 0x492F64, 0x69314C, 0x6E3630];
        hex(if self.dark { DARK } else { LIGHT }[i.min(8)], 1.0)
    }

    /// Texto sobre [`Look::tone_tag`].
    pub fn tone_text(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.86) } else { hex(0x32302C, 1.0) }
    }

    /// Contorno de controle.
    pub fn stroke(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.07) } else { hex(0x000000, 0.06) }
    }

    /// Trilho de barras e gráficos.
    pub fn track(&self) -> Color {
        if self.dark { hex(0xFFFFFF, 0.08) } else { hex(0x000000, 0.10) }
    }

    /// Sucesso (bolinha "ligado").
    pub fn success(&self) -> Color {
        if self.dark { hex(0x6CCB5F, 1.0) } else { hex(0x0F7B0F, 1.0) }
    }

    /// Atenção (uso alto).
    pub fn caution(&self) -> Color {
        if self.dark { hex(0xFCE100, 1.0) } else { hex(0x9D5D00, 1.0) }
    }

    /// Crítico (uso muito alto, ação perigosa).
    pub fn critical(&self) -> Color {
        if self.dark { hex(0xFF99A4, 1.0) } else { hex(0xC42B1C, 1.0) }
    }

    /// Cor de um uso `frac` (0..1): destaque; atenção ≥ 80%; crítico ≥ 95%.
    pub fn level(&self, frac: f32) -> Color {
        if frac >= 0.95 {
            self.critical()
        } else if frac >= 0.80 {
            self.caution()
        } else {
            self.accent
        }
    }
}

/// Tema base do iced a partir do [`Look`].
pub fn base(l: &Look) -> iced::Theme {
    let p = iced::theme::Palette {
        background: l.window_bg(),
        text: l.text(),
        primary: l.accent,
        success: l.success(),
        warning: l.caution(),
        danger: l.critical(),
    };
    iced::Theme::custom("frog-devland", p)
}

/// Fonte de texto do Windows 11.
pub const FONT: Font = Font::with_name("Segoe UI Variable Text");
/// Mesma família em semibold (títulos, valores).
pub const FONT_STRONG: Font = Font { weight: iced::font::Weight::Semibold, ..FONT };

/// Rampa tipográfica Fluent (tamanho, altura de linha) em DIPs.
pub const CAPTION: (f32, f32) = (12.0, 16.0);
/// Ver [`CAPTION`].
pub const BODY: (f32, f32) = (14.0, 20.0);
/// Ver [`CAPTION`].
pub const SUBTITLE: (f32, f32) = (20.0, 28.0);
/// Título de página (Task Land: título da tarefa/quadro), semibold.
pub const TITLE: (f32, f32) = (28.0, 36.0);

fn styled<'a>(s: impl text::IntoFragment<'a>, (size, lh): (f32, f32), font: Font, c: Color) -> Text<'a> {
    text(s).size(size).line_height(text::LineHeight::Absolute(lh.into())).font(font).color(c)
}

/// Legenda (12/16, secundária).
pub fn caption<'a>(l: &Look, s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, CAPTION, FONT, l.text_secondary())
}

/// Corpo (14/20).
pub fn body<'a>(l: &Look, s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, BODY, FONT, l.text())
}

/// Corpo em semibold (14/20): títulos de cartão, valores.
pub fn strong<'a>(l: &Look, s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, BODY, FONT_STRONG, l.text())
}

/// Subtítulo (20/28, semibold).
pub fn subtitle<'a>(l: &Look, s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, SUBTITLE, FONT_STRONG, l.text())
}

/// Título de página (`TITLE`).
pub fn title<'a>(l: &Look, s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, TITLE, FONT_STRONG, l.text())
}

// Grade compacta (Fluent compact). Painel = cartão com margem `PANEL_INSET`; tudo dentro dele (cabeçalho,
// linhas) tem recuo horizontal `ROW_PAD`: o conteúdo começa e as ações terminam a 12 da borda do cartão.

/// Ícone de linha/botão (DIPs).
pub const ICON: f32 = 16.0;
/// Ícone pequeno (chevrons, rótulos de grupo).
pub const ICON_SM: f32 = 12.0;
/// Ícone de app em lista de processos (DIPs).
pub const ICON_MD: f32 = 20.0;
/// Ícone de app em lista de janelas (DIPs).
pub const ICON_LG: f32 = 24.0;
/// Caixa fixa do elemento à esquerda de uma linha (bolinha ou ícone centrado): o texto começa sempre no mesmo x.
pub const LIST_LEAD: f32 = 16.0;
/// Margem do painel (as linhas "sangram" até aqui no hover).
pub const PANEL_INSET: f32 = 4.0;
/// Recuo horizontal de cabeçalhos e linhas dentro do painel.
pub const ROW_PAD: f32 = 8.0;
/// Distância do conteúdo à borda do cartão (`PANEL_INSET + ROW_PAD`).
pub const LIST_INSET: f32 = PANEL_INSET + ROW_PAD;
/// Cabeçalho de painel.
pub const HEADER_H: f32 = 32.0;
/// Linha de lista com uma linha de texto / com duas.
pub const ROW_H_1: f32 = 32.0;
/// Ver [`ROW_H_1`].
pub const ROW_H_2: f32 = 40.0;
/// Linha com ícone de app grande ([`ICON_LG`]) e duas linhas de texto.
pub const ROW_H_3: f32 = 48.0;
/// Linha de métrica (rótulo, valor, gráfico).
pub const METRIC_H: f32 = 28.0;
/// Colunas da linha de métrica: rótulo e valor (alinhado à direita). Dev › Sistema e Claude Land › Limites.
pub const METRIC_LABEL_W: f32 = 76.0;
/// Coluna do valor da linha de métrica (alinhado à direita).
pub const METRIC_VALUE_W: f32 = 96.0;
/// Margem da janela.
pub const WIN_PAD: f32 = 8.0;
/// Trilho de navegação: largura e item (quadrado).
pub const RAIL_W: f32 = 36.0;
/// Ver [`RAIL_W`].
pub const RAIL_ITEM: f32 = 32.0;
/// Espaço mínimo (título ↔ legenda).
pub const SPACE_XXS: f32 = 2.0;
/// Altura de controle (botão) Fluent compacto.
pub const CONTROL_H: f32 = 28.0;
/// Espaço pequeno da grade.
pub const SPACE_XS: f32 = 4.0;
/// Bolinha de status.
pub const DOT: f32 = 8.0;
/// Altura do mini-gráfico embutido na linha.
pub const SPARK_H: f32 = 20.0;

/// Raio de cartão/janela e de controle (Win11).
pub const RADIUS_CARD: f32 = 8.0;
/// Ver [`RADIUS_CARD`].
pub const RADIUS_CONTROL: f32 = 4.0;
/// Espaço da grade (Fluent: múltiplos de 4).
pub const GAP: f32 = 8.0;
/// Quanto tempo um "Copiado" (✓ no destaque) fica depois de copiar, em todas as ilhas.
pub const COPIED_FOR: std::time::Duration = std::time::Duration::from_millis(1500);
/// Margem interna de cartão; espaço entre a caixa da linha e o texto.
pub const PAD: f32 = 12.0;

/// Raiz da ilha: preenche a janela (margem `WIN_PAD`); fundo = `window_bg()` (sólido sem material, camada a `tint` sobre Mica/Acrylic).
pub fn window<'a, M: 'a>(l: &Look, content: impl Into<Element<'a, M>>) -> Container<'a, M> {
    let bg = l.window_bg();
    container(content).padding(WIN_PAD).width(Length::Fill).height(Length::Fill).style(move |_| container::Style {
        background: (bg.a > 0.0).then_some(Background::Color(bg)),
        ..Default::default()
    })
}

/// Cartão (camada sobre o material) com contorno sutil.
pub fn card<'a, M: 'a>(l: &Look, content: impl Into<Element<'a, M>>) -> Container<'a, M> {
    let (bg, stroke) = (l.card(), l.card_stroke());
    container(content).padding(PAD).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: RADIUS_CARD.into(), width: 1.0, color: stroke },
        ..Default::default()
    })
}

fn mix(a: Color, b: Color, k: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * k, g: a.g + (b.g - a.g) * k, b: a.b + (b.b - a.b) * k, a: a.a + (b.a - a.a) * k }
}

/// Botão de destaque (ação principal): fundo [`Look::accent`].
pub fn button_accent(l: &Look) -> impl Fn(&iced::Theme, Status) -> ButtonStyle + use<> {
    let (bg, fg, off, off_fg) = (l.accent, l.on_accent, l.accent_disabled(), l.text_tertiary());
    move |_, st| {
        let b = match st {
            Status::Hovered => mix(bg, fg, 0.08),
            Status::Pressed => mix(bg, fg, 0.18),
            Status::Disabled => off,
            Status::Active => bg,
        };
        let fg = if st == Status::Disabled { off_fg } else { fg };
        ButtonStyle { background: Some(Background::Color(b)), text_color: fg, border: Border { radius: RADIUS_CONTROL.into(), ..Border::default() }, ..ButtonStyle::default() }
    }
}

/// Botão comum (secundário): fundo de controle com contorno. `danger` = vermelho (ação armada).
pub fn button_subtle(l: &Look, danger: bool) -> impl Fn(&iced::Theme, Status) -> ButtonStyle + use<> {
    let dark = l.dark;
    let [fill, hover, press] = l.control_fill();
    let (text, stroke) = (l.text(), l.stroke());
    let crit = l.critical();
    move |_, st| {
        let mut b = match st {
            Status::Hovered => hover,
            Status::Pressed => press,
            _ => fill,
        };
        let mut fg = text;
        if danger {
            b = Color { a: if dark { 0.22 } else { 0.12 }, ..crit };
            fg = crit;
        }
        ButtonStyle {
            background: Some(Background::Color(b)),
            text_color: fg,
            border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: if danger { Color { a: 0.5, ..crit } } else { stroke } },
            ..ButtonStyle::default()
        }
    }
}

/// Fundo de controle (container com cara de botão comum): preenchimento + contorno, raio 4.
/// `danger` = contorno vermelho (ação destrutiva em curso).
pub fn control_surface(l: &Look, danger: bool) -> impl Fn(&iced::Theme) -> container::Style + use<> {
    let fill = l.control_fill()[0];
    let stroke = if danger { Color { a: 0.6, ..l.critical() } } else { l.stroke() };
    move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: stroke },
        ..Default::default()
    }
}

/// Preenchimento da esquerda até `frac` (0..1) em `c` a 30%, raio 4 (botão "segure para…").
pub fn fill_progress<'a, M: 'a>(frac: f32, c: Color) -> Element<'a, M> {
    canvas(Fill { frac: frac.clamp(0.0, 1.0), color: Color { a: 0.30 * c.a, ..c } }).width(Length::Fill).height(Length::Fill).into()
}

struct Fill {
    frac: f32,
    color: Color,
}

impl<M> canvas::Program<M> for Fill {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        if self.frac > 0.0 {
            let w = (b.width * self.frac).max(RADIUS_CONTROL * 2.0);
            f.fill(&canvas::Path::rounded_rectangle(Point::ORIGIN, iced::Size::new(w, b.height), RADIUS_CONTROL.into()), self.color);
        }
        vec![f.into_geometry()]
    }
}

/// Barra indeterminada (Fluent ProgressBar sem valor): segmento de 40% correndo; `phase` 0..1.
pub fn indeterminate<'a, M: 'a>(l: &Look, phase: f32) -> Element<'a, M> {
    canvas(Indeterminate { phase, fill: l.accent, track: l.track() }).width(Length::Fill).height(4).into()
}

struct Indeterminate {
    phase: f32,
    fill: Color,
    track: Color,
}

impl<M> canvas::Program<M> for Indeterminate {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        let h = b.height;
        let pill = |x: f32, w: f32| canvas::Path::rounded_rectangle(Point::new(x, 0.0), iced::Size::new(w, h), (h / 2.0).into());
        f.fill(&pill(0.0, b.width), self.track);
        // Segmento entra pela esquerda e sai pela direita (ease in-out), recortado nas bordas.
        let seg = b.width * 0.4;
        let p = self.phase.clamp(0.0, 1.0);
        let e = p * p * (3.0 - 2.0 * p);
        let x = -seg + (b.width + seg) * e;
        let (x0, x1) = (x.max(0.0), (x + seg).min(b.width));
        if x1 - x0 > 0.5 {
            f.fill(&pill(x0, x1 - x0), self.fill);
        }
        vec![f.into_geometry()]
    }
}

/// Bolinha de status (`d` DIPs).
pub fn dot<'a, M: 'a>(c: Color, d: f32) -> Element<'a, M> {
    container(Space::new().width(d).height(d))
        .style(move |_| container::Style { background: Some(Background::Color(c)), border: Border { radius: (d / 2.0).into(), ..Border::default() }, ..Default::default() })
        .into()
}

/// Barra de uso: trilho + preenchimento `frac` (0..1) em `c`, altura 4, raio 2.
pub fn meter<'a, M: 'a>(l: &Look, frac: f32, c: Color) -> Element<'a, M> {
    canvas(Meter { frac: frac.clamp(0.0, 1.0), fill: c, track: l.track() }).width(Length::Fill).height(4).into()
}

struct Meter {
    frac: f32,
    fill: Color,
    track: Color,
}

impl<M> canvas::Program<M> for Meter {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        let h = b.height;
        let pill = |x: f32, w: f32| canvas::Path::rounded_rectangle(Point::new(x, 0.0), iced::Size::new(w, h), (h / 2.0).into());
        f.fill(&pill(0.0, b.width), self.track);
        let w = (b.width * self.frac).max(if self.frac > 0.0 { h } else { 0.0 });
        if w > 0.0 {
            f.fill(&pill(0.0, w), self.fill);
        }
        vec![f.into_geometry()]
    }
}

/// Pontos que cabem no mini-gráfico (uma amostra por ponto).
pub const SPARK_POINTS: usize = 60;

/// Mini-gráfico das últimas amostras (0..1) sobre uma área de fundo (raio 4): linha em `c`, área a 18%.
/// Escala fixa 0..100% (uso baixo fica baixo, como no Gerenciador de Tarefas).
pub fn sparkline<'a, M: 'a>(l: &Look, samples: Vec<f32>, c: Color, height: f32) -> Element<'a, M> {
    let bg = Color { a: l.track().a * 0.7, ..l.track() };
    canvas(Spark { samples, color: c, bg }).width(Length::Fill).height(height).into()
}

struct Spark {
    samples: Vec<f32>,
    color: Color,
    bg: Color,
}

impl<M> canvas::Program<M> for Spark {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        f.fill(&canvas::Path::rounded_rectangle(Point::ORIGIN, b.size(), RADIUS_CONTROL.into()), self.bg);
        let n = self.samples.len();
        if n >= 1 {
            // Área útil recuada (a linha não vaza pelos cantos arredondados). Mais nova na borda direita,
            // passo fixo: o gráfico "corre" para a esquerda.
            let inset = RADIUS_CONTROL / 2.0;
            let (w, h) = (b.width - 2.0 * inset, b.height - 2.0 * inset);
            let step = w / (crate::SPARK_POINTS - 1) as f32;
            let x0 = inset + w - step * (n - 1) as f32;
            let pt = |i: usize, v: f32| Point::new(x0 + step * i as f32, inset + h * (1.0 - v.clamp(0.0, 1.0)));
            // Antes de encher: o trecho ainda sem dados vira uma linha tênue no 1º valor.
            if x0 > inset + 0.5 {
                let y = pt(0, self.samples[0]).y;
                let lead = canvas::Path::line(Point::new(inset, y), Point::new(x0, y));
                f.stroke(&lead, canvas::Stroke::default().with_color(Color { a: 0.35 * self.color.a, ..self.color }).with_width(1.0));
            }
        }
        if n >= 2 {
            let inset = RADIUS_CONTROL / 2.0;
            let (w, h) = (b.width - 2.0 * inset, b.height - 2.0 * inset);
            let step = w / (crate::SPARK_POINTS - 1) as f32;
            let x0 = inset + w - step * (n - 1) as f32;
            let pt = |i: usize, v: f32| Point::new(x0 + step * i as f32, inset + h * (1.0 - v.clamp(0.0, 1.0)));
            let line = canvas::Path::new(|p| {
                p.move_to(pt(0, self.samples[0]));
                for (i, v) in self.samples.iter().enumerate().skip(1) {
                    p.line_to(pt(i, *v));
                }
            });
            let area = canvas::Path::new(|p| {
                p.move_to(Point::new(x0, inset + h));
                for (i, v) in self.samples.iter().enumerate() {
                    p.line_to(pt(i, *v));
                }
                p.line_to(Point::new(inset + w, inset + h));
                p.close();
            });
            f.fill(&area, Color { a: 0.18 * self.color.a, ..self.color });
            f.stroke(&line, canvas::Stroke::default().with_color(self.color).with_width(1.5).with_line_join(canvas::LineJoin::Round));
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_system_or_override() {
        let sys = SystemColors { dark: false, accent: [0, 120, 212, 255], accent_light: [150, 200, 255, 255], accent_dark: [0, 80, 150, 255], transparency: true };
        let t = Theme::default();
        let l = Look::new(&t, Some(sys));
        assert!(!l.dark);
        assert_eq!(l.accent, Color::from_rgba8(0, 80, 150, 1.0)); // claro → AccentDark1
        assert_eq!(l.on_accent, Color::WHITE);
        let t = Theme { mode: Mode::Dark, ..Theme::default() };
        let l = Look::new(&t, Some(sys));
        assert!(l.dark && l.on_accent == Color::BLACK); // escuro → AccentLight2 (claro) + texto preto
        let pink = Theme { accent: Accent::Fixed(Rgba::new(255, 79, 154, 255)), ..Theme::default() };
        assert_eq!(Look::new(&pink, Some(sys)).on_accent, Color::BLACK, "rosa: preto tem mais contraste");
        assert_eq!(l.level(0.5), l.accent);
        assert_eq!(l.level(0.96), l.critical());
        // Material igual ao da barra: acrílico com transparência, sólido sem.
        assert_eq!(l.backdrop, Backdrop::Acrylic);
        let opaque = SystemColors { transparency: false, ..sys };
        assert_eq!(Look::new(&Theme::default(), Some(opaque)).backdrop, Backdrop::None);
    }
}
