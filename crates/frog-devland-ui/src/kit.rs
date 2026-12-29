//! Componentes compostos do Fluent compacto, sobre os tokens de [`crate::Look`]. Padrão único:
//! trilho de navegação + painéis (cartão com cabeçalho e linhas); estados (esqueleto, aviso, ocupado)
//! sempre dentro do painel, na altura das linhas.
use crate::icons::{self, Icon};
use crate::{
    CAPTION, FONT, FONT_STRONG, HEADER_H, LIST_LEAD, Look, PAD, PANEL_INSET, RADIUS_CONTROL, RAIL_ITEM, RAIL_W, ROW_PAD, SPACE_XS, SPACE_XXS, caption, dot, mix,
    strong,
};
use iced::widget::button::{Status, Style as ButtonStyle};
use iced::widget::{Column, Row, Space, button, canvas, container, scrollable, stack, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, mouse};

/// Botão só com ícone (lado).
pub const ICON_BUTTON: f32 = 28.0;
/// Espaço entre itens do trilho.
const RAIL_GAP: f32 = 4.0;
/// Altura do indicador do item ativo (Fluent NavigationView).
const INDICATOR_H: f32 = 16.0;
/// Atraso do tooltip.
const TIP_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

fn plain<'a>(s: impl text::IntoFragment<'a>, (size, lh): (f32, f32), font: iced::Font) -> iced::widget::Text<'a> {
    text(s).size(size).line_height(text::LineHeight::Absolute(lh.into())).font(font)
}

/// Selo de um item do trilho.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Badge {
    /// Sem selo.
    None,
    /// Bolinha de status.
    Dot(Color),
}

/// Separação extra antes dos itens de rodapé do trilho (ex.: Opções).
const RAIL_FOOTER_GAP: f32 = 12.0;

/// Altura do trilho com `n` itens, `footer` deles no rodapé.
pub fn rail_height(n: usize, footer: usize) -> f32 {
    n as f32 * RAIL_ITEM + n.saturating_sub(1) as f32 * RAIL_GAP + if footer > 0 { RAIL_FOOTER_GAP } else { 0.0 }
}

/// Trilho de navegação (Fluent NavigationView compacto): itens 32×32 com dica e selo; o ativo tem fundo
/// sutil; o indicador 3×16 de destaque fica na borda esquerda do trilho (x = 0, fora do botão), na posição
/// `pos` (índice fracionário, animável). Os últimos `footer` itens ficam separados (rodapé).
pub fn rail<'a, M: Clone + 'a>(l: &Look, items: &[(Icon, &'a str, Badge)], footer: usize, selected: usize, pos: f32, on: impl Fn(usize) -> M) -> Element<'a, M> {
    let (txt, sec) = (l.text(), l.text_secondary());
    let [hover, press] = l.subtle_fill();
    let mut col = Column::new().spacing(RAIL_GAP);
    for (i, (icon, label, badge)) in items.iter().enumerate() {
        let sel = i == selected;
        let glyph = icons::icon(*icon, crate::ICON, if sel { txt } else { sec });
        let mut face: Vec<Element<'a, M>> = vec![container(glyph).center(RAIL_ITEM).into()];
        match *badge {
            Badge::None => {}
            Badge::Dot(c) => face.push(container(dot(c, 6.0)).align_right(RAIL_ITEM).padding(SPACE_XS).into()),
        }
        let b = button(iced::widget::Stack::with_children(face).width(RAIL_ITEM).height(RAIL_ITEM))
            .width(RAIL_ITEM)
            .height(RAIL_ITEM)
            .padding(0)
            .on_press(on(i))
            .style(move |_, st| ButtonStyle {
                // Ativo = preenchimento sutil; ativo com hover = o tom seguinte (há retorno ao passar o mouse).
                background: match (st, sel) {
                    (Status::Pressed, _) | (Status::Hovered, true) => Some(Background::Color(press)),
                    (Status::Hovered, false) | (_, true) => Some(Background::Color(hover)),
                    _ => None,
                },
                border: Border { radius: RADIUS_CONTROL.into(), ..Border::default() },
                ..ButtonStyle::default()
            });
        if footer > 0 && i + footer == items.len() {
            col = col.push(Space::new().height(RAIL_FOOTER_GAP - RAIL_GAP));
        }
        col = col.push(tip_right(l, b, label));
    }
    let n = items.len().max(1);
    let first_footer = n.saturating_sub(footer) as f32;
    let ind = canvas(Indicator { pos, first_footer: if footer > 0 { Some(first_footer) } else { None }, color: l.accent }).width(3).height(rail_height(n, footer));
    // Indicador na borda esquerda do trilho, afastado do ícone; o respiro no topo centra o 1º ícone ao do
    // 1º cabeçalho.
    let inset = iced::Padding { left: RAIL_W - RAIL_ITEM, ..iced::Padding::ZERO };
    container(stack![container(col).padding(inset), ind])
        .width(RAIL_W)
        .padding(iced::Padding { top: PANEL_INSET + (HEADER_H - RAIL_ITEM) / 2.0, ..iced::Padding::ZERO })
        .into()
}

struct Indicator {
    pos: f32,
    /// Índice do 1º item de rodapé (depois da separação extra).
    first_footer: Option<f32>,
    color: Color,
}

impl<M> canvas::Program<M> for Indicator {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        // A separação do rodapé entra aos poucos quando o indicador passa para o rodapé (deslize contínuo).
        let extra = self.first_footer.map_or(0.0, |f| (self.pos - (f - 1.0)).clamp(0.0, 1.0) * RAIL_FOOTER_GAP);
        let y = self.pos * (RAIL_ITEM + RAIL_GAP) + extra + (RAIL_ITEM - INDICATOR_H) / 2.0;
        let p = canvas::Path::rounded_rectangle(Point::new(0.0, y), iced::Size::new(b.width, INDICATOR_H), (b.width / 2.0).into());
        f.fill(&p, self.color);
        vec![f.into_geometry()]
    }
}

/// Controle segmentado: trilho com os itens; o selecionado vira "cartão" com contorno.
pub fn segmented<'a, M: Clone + 'a>(l: &Look, items: &[&'a str], selected: usize, on: impl Fn(usize) -> M) -> Element<'a, M> {
    segmented_with(l, items.len(), selected, |i, sel| plain(items[i], CAPTION, if sel { FONT_STRONG } else { FONT }).into(), |_| None, on)
}

/// Segmentado genérico: `face(i, selecionado)` desenha cada item; `tip(i)` = dica opcional.
fn segmented_with<'a, M: Clone + 'a>(
    l: &Look,
    n: usize,
    selected: usize,
    face: impl Fn(usize, bool) -> Element<'a, M>,
    tip_of: impl Fn(usize) -> Option<&'a str>,
    on: impl Fn(usize) -> M,
) -> Element<'a, M> {
    let (track, card_bg, stroke, txt, sec) = (l.control_fill()[0], l.card_selected(), l.stroke(), l.text(), l.text_secondary());
    let hover = l.subtle_fill()[0];
    let mut row = Row::new().spacing(SPACE_XXS);
    for i in 0..n {
        let sel = i == selected;
        let b = button(container(face(i, sel)).center_y(20).padding([0, 10]))
            .height(20)
            .padding(0)
            .on_press_maybe((!sel).then(|| on(i)))
            .style(move |_, st| ButtonStyle {
                // Não selecionado com hover: preenchimento sutil (retorno também para itens desenhados).
                background: if sel { Some(Background::Color(card_bg)) } else { matches!(st, Status::Hovered).then_some(Background::Color(hover)) },
                text_color: if sel || matches!(st, Status::Hovered) { txt } else { sec },
                border: Border { radius: (RADIUS_CONTROL - 2.0).into(), width: if sel { 1.0 } else { 0.0 }, color: stroke },
                ..ButtonStyle::default()
            });
        row = row.push(match tip_of(i) {
            Some(t) => tip(l, b, t),
            None => b.into(),
        });
    }
    container(row)
        .padding(2)
        .style(move |_| container::Style { background: Some(Background::Color(track)), border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: stroke }, ..Default::default() })
        .into()
}

/// Largura/altura do indicador do item ativo do [`selector_bar`] (Fluent SelectorBar).
const SELECTOR_IND: (f32, f32) = (16.0, 3.0);

/// Seletor de seções no topo (Fluent SelectorBar): textos sem moldura; o ativo em semibold com uma pílula
/// de destaque embaixo; os outros em secundário, hover sutil. Já vem na faixa do topo da aba (altura
/// `HEADER_H + 2·PANEL_INSET`): é o 1º item da coluna de painéis.
pub fn selector_bar<'a, M: Clone + 'a>(l: &Look, items: &[&'a str], selected: usize, on: impl Fn(usize) -> M) -> Element<'a, M> {
    let (txt, sec, accent) = (l.text(), l.text_secondary(), l.accent);
    let [hover, press] = l.subtle_fill();
    let h = HEADER_H;
    let mut row = Row::new().spacing(SPACE_XS);
    for (i, label) in items.iter().enumerate() {
        let sel = i == selected;
        let ind_color = if sel { accent } else { Color::TRANSPARENT };
        let ind = container(Space::new().width(SELECTOR_IND.0).height(SELECTOR_IND.1))
            .style(move |_| container::Style { background: Some(Background::Color(ind_color)), border: Border { radius: (SELECTOR_IND.1 / 2.0).into(), ..Border::default() }, ..Default::default() });
        let face = Column::new()
            .push(Space::new().height(SELECTOR_IND.1))
            .push(container(plain(*label, crate::BODY, if sel { FONT_STRONG } else { FONT }).color(if sel { txt } else { sec })).center_x(Length::Shrink).height(Length::Fill).center_y(Length::Fill))
            .push(ind)
            .align_x(Alignment::Center)
            .height(h);
        let b = button(face).height(h).padding([0.0, PAD]).on_press_maybe((!sel).then(|| on(i))).style(move |_, st| ButtonStyle {
            background: match st {
                Status::Hovered if !sel => Some(Background::Color(hover)),
                Status::Pressed if !sel => Some(Background::Color(press)),
                _ => None,
            },
            text_color: txt,
            border: Border { radius: RADIUS_CONTROL.into(), ..Border::default() },
            ..ButtonStyle::default()
        });
        row = row.push(b);
    }
    // Faixa do topo: centrada na altura do 1º cabeçalho de cartão (bate com o 1º ícone do trilho).
    container(row).center_y(HEADER_H + 2.0 * PANEL_INSET).into()
}

/// Caixa de pesquisa (Fluent AutoSuggestBox compacta, altura `CONTROL_H`). A ilha não tem teclado: fora de
/// `typing` é um botão com a mesma cara (clique = `start`, que liga o teclado e foca `id`); digitando, é um
/// `text_input` com sublinhado de destaque. × limpa (`clear`) quando há texto.
#[allow(clippy::too_many_arguments)]
pub fn search_box<'a, M: Clone + 'a>(
    l: &Look,
    value: &'a str,
    placeholder: &'a str,
    typing: bool,
    id: &'static str,
    start: M,
    on_input: impl Fn(String) -> M + 'a,
    submit: M,
    clear: M,
    width: f32,
) -> Element<'a, M> {
    use iced::widget::text_input;
    let selection = l.selection();
    let (fill, stroke, accent, txt, sec) = (l.control_fill()[0], l.stroke(), l.accent, l.text(), l.text_secondary());
    let h = crate::CONTROL_H;
    let field: Element<'a, M> = if typing {
        text_input(placeholder, value)
            .id(iced::widget::Id::new(id))
            .on_input(on_input)
            .on_submit(submit)
            .font(FONT)
            .size(crate::BODY.0)
            .padding(0)
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: sec,
                placeholder: sec,
                value: txt,
                selection,
            })
            .into()
    } else if value.is_empty() {
        plain(placeholder, crate::BODY, FONT).color(sec).wrapping(text::Wrapping::None).into()
    } else {
        plain(value, crate::BODY, FONT).color(txt).wrapping(text::Wrapping::None).into()
    };
    let mut row = Row::new()
        .push(icons::icon(icons::SEARCH, crate::ICON_SM, sec))
        .push(container(field).width(Length::Fill).clip(true))
        .spacing(crate::GAP)
        .align_y(Alignment::Center);
    if !value.is_empty() {
        row = row.push(button(container(icons::icon(icons::CLOSE, crate::ICON_SM, sec)).center(20)).width(20).height(20).padding(0).on_press(clear).style(row_style(l)));
    }
    // Fluent TextBox: contorno neutro sempre; digitando, sublinhado de destaque de 2 na base.
    let under = if typing { accent } else { Color::TRANSPARENT };
    let line = container(Space::new().width(Length::Fill).height(SPACE_XXS)).style(move |_| container::Style { background: Some(Background::Color(under)), ..Default::default() });
    let inner = Column::new().push(container(row).height(Length::Fill).padding([0.0, crate::GAP]).center_y(Length::Fill)).push(line);
    let face = |bg: Color| {
        container(inner).height(h).width(width).clip(true).style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: stroke },
            ..Default::default()
        })
    };
    if typing {
        face(fill).into()
    } else {
        // Botão com a cara da caixa (hover = preenchimento secundário); o × é mais interno e só limpa.
        let hover = l.control_fill()[1];
        button(face(fill)).padding(0).on_press(start).style(move |_, st| ButtonStyle {
            background: matches!(st, Status::Hovered).then_some(Background::Color(hover)),
            border: Border { radius: RADIUS_CONTROL.into(), ..Border::default() },
            ..ButtonStyle::default()
        }).into()
    }
}

/// `face` com o realce sutil do hover por cima (botões que não são `button`, ex.: "segure para…"): sem
/// mensagem nem `update`.
pub fn hover_veil<'a, M: 'a>(l: &Look, face: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let fill = l.subtle_fill()[0];
    let veil = container(Space::new().width(Length::Fill).height(Length::Fill))
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: RADIUS_CONTROL.into(), ..Border::default() }, ..Default::default() });
    iced::widget::hover(face, veil)
}

/// Lista de escolha (Fluent ComboBox compacto, altura `CONTROL_H`): preenchimento e contorno de controle;
/// o menu é um flyout com a opção atual no preenchimento sutil.
pub fn select<'a, M: Clone + 'a>(l: &Look, options: Vec<String>, selected: Option<String>, width: f32, on: impl Fn(String) -> M + 'a) -> Element<'a, M> {
    use iced::widget::{overlay::menu, pick_list};
    let (fill, stroke, txt, sec, ter) = (l.control_fill(), l.stroke(), l.text(), l.text_secondary(), l.text_tertiary());
    let (menu_bg, menu_sel, shadow) = (l.flyout(), l.subtle_fill()[0], l.shadow(true));
    pick_list(options, selected, on)
        .font(FONT)
        .text_size(crate::BODY.0)
        .text_line_height(text::LineHeight::Absolute(crate::BODY.1.into()))
        .padding([SPACE_XS, ROW_PAD])
        .width(width)
        .handle(pick_list::Handle::Arrow { size: Some(crate::ICON_SM.into()) })
        .style(move |_, st| pick_list::Style {
            text_color: txt,
            placeholder_color: ter,
            handle_color: sec,
            background: Background::Color(if matches!(st, pick_list::Status::Hovered) { fill[1] } else { fill[0] }),
            border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: stroke },
        })
        .menu_style(move |_| menu::Style {
            background: Background::Color(menu_bg),
            border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: stroke },
            text_color: txt,
            selected_text_color: txt,
            selected_background: Background::Color(menu_sel),
            shadow,
        })
        .into()
}

/// Barrinha de uso fina (2 DIP) sem canvas: trilho + preenchimento `frac` na cor `c` (listas longas).
pub fn bar<'a, M: 'a>(l: &Look, frac: f32, c: Color) -> Element<'a, M> {
    const H: f32 = 2.0;
    let track = l.track();
    // Em milésimos: `FillPortion` não aceita fração; 0 = só o trilho.
    let fill = (frac.clamp(0.0, 1.0) * 1000.0).round() as u16;
    let pill = move |col: Color| move |_: &iced::Theme| container::Style { background: Some(Background::Color(col)), border: Border { radius: (H / 2.0).into(), ..Border::default() }, ..Default::default() };
    let mut r = Row::new().height(H).width(Length::Fill);
    if fill > 0 {
        r = r.push(container(Space::new()).width(Length::FillPortion(fill)).height(H).style(pill(c)));
    }
    if fill < 1000 {
        r = r.push(Space::new().width(Length::FillPortion(1000 - fill)).height(H));
    }
    container(r).width(Length::Fill).height(H).style(pill(track)).into()
}

/// Estilo "link" (ação secundária dentro de um painel, ex.: "+ Nova tarefa"): sem caixa; o texto (e o
/// ícone de [`icons::glyph`]) vai de secundário a primário no hover e a terciário pressionado.
pub fn link_style(l: &Look) -> impl Fn(&iced::Theme, Status) -> ButtonStyle + use<> {
    // Repouso secundário (ação; o terciário não passa no contraste do claro).
    let (rest, hover, press, off) = (l.text_secondary(), l.text(), l.text_tertiary(), l.text_tertiary());
    move |_, st| ButtonStyle {
        background: None,
        text_color: match st {
            Status::Hovered => hover,
            Status::Pressed => press,
            Status::Disabled => off,
            Status::Active => rest,
        },
        ..ButtonStyle::default()
    }
}

/// Botão "link": ícone + rótulo com [`link_style`], altura `h`.
pub fn link<'a, M: Clone + 'a>(l: &Look, i: Icon, label: &'a str, h: f32, m: M) -> button::Button<'a, M> {
    button(Row::new().push(icons::glyph(i, crate::ICON_SM)).push(plain(label, crate::BODY, FONT)).spacing(crate::GAP).align_y(Alignment::Center))
        .height(h)
        .padding(0)
        .on_press(m)
        .style(link_style(l))
}

/// Estilo de linha de lista: transparente; hover/pressionado com o preenchimento sutil (Fluent SubtleFill).
pub fn row_style(l: &Look) -> impl Fn(&iced::Theme, Status) -> ButtonStyle + use<> {
    let [fill, press] = l.subtle_fill();
    let txt = l.text();
    move |_, st| ButtonStyle {
        background: match st {
            Status::Hovered => Some(Background::Color(fill)),
            Status::Pressed => Some(Background::Color(press)),
            _ => None,
        },
        text_color: txt,
        border: Border { radius: RADIUS_CONTROL.into(), ..Border::default() },
        ..ButtonStyle::default()
    }
}

/// Botão só com ícone (Fluent "subtle"): transparente; hover com preenchimento. `None` = desabilitado.
/// `color` = cor do ícone (habilitado).
pub fn icon_button<'a, M: Clone + 'a>(l: &Look, i: Icon, color: Color, m: Option<M>) -> button::Button<'a, M> {
    let fg = if m.is_some() { color } else { l.text_tertiary() };
    button(container(icons::icon(i, crate::ICON, fg)).center(ICON_BUTTON))
        .width(ICON_BUTTON)
        .height(ICON_BUTTON)
        .padding(0)
        .on_press_maybe(m)
        .style(row_style(l))
}

fn tip_body<'a, M: 'a>(l: &Look, label: &'a str) -> Element<'a, M> {
    let (bg, stroke, fg) = (l.flyout(), l.stroke(), l.text());
    container(plain(label, CAPTION, FONT).color(fg))
        .padding([4, 8])
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: RADIUS_CONTROL.into(), width: 1.0, color: stroke }, ..Default::default() })
        .into()
}

/// `content` com dica (tooltip Fluent) acima, após meio segundo.
pub fn tip<'a, M: 'a>(l: &Look, content: impl Into<Element<'a, M>>, label: &'a str) -> Element<'a, M> {
    tooltip(content, tip_body(l, label), tooltip::Position::Top).gap(4).delay(TIP_DELAY).into()
}

fn tip_right<'a, M: 'a>(l: &Look, content: impl Into<Element<'a, M>>, label: &'a str) -> Element<'a, M> {
    tooltip(content, tip_body(l, label), tooltip::Position::Right).gap(6).delay(TIP_DELAY).into()
}

/// Chip (porta, etiqueta): pílula de 20 com legenda; com `m`, clicável (realça no hover).
pub fn chip<'a, M: Clone + 'a>(l: &Look, label: impl text::IntoFragment<'a>, accent: bool, m: Option<M>) -> Element<'a, M> {
    let base = l.track();
    let fg = if accent { l.accent } else { l.text_secondary() };
    let hover = mix(base, l.text(), 0.08);
    button(container(plain(label, CAPTION, FONT)).center_y(20).padding([0, 8]))
        .height(20)
        .padding(0)
        .on_press_maybe(m)
        .style(move |_, st| ButtonStyle {
            background: Some(Background::Color(if matches!(st, Status::Hovered | Status::Pressed) { hover } else { base })),
            text_color: fg,
            border: Border { radius: 10.0.into(), ..Border::default() },
            ..ButtonStyle::default()
        })
        .into()
}

/// Rolagem vertical que preenche a altura, com barra fina (4 px, só o polegar) afastada 4 px; a barra só
/// aparece quando o conteúdo não cabe.
pub fn scroll<'a, M: 'a>(l: &Look, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    // Barra flutuante (sem `spacing`): não ocupa largura, então o conteúdo não pula para o lado quando ela
    // aparece por um instante (a ilha ainda ajustando a altura a um conteúdo que cresceu).
    let bar = scrollable::Scrollbar::new().width(4).scroller_width(4);
    scrollable(content)
        .direction(scrollable::Direction::Vertical(bar))
        .height(Length::Fill)
        .style(scroll_style(l))
        .into()
}

/// Estilo da rolagem fina (polegar de 4 no tom terciário: 30% parado, 50% com o mouse em cima, 80% na
/// barra/arrastando; sem trilho), vertical e horizontal. Para `scrollable`s montados à mão.
pub fn scroll_style(l: &Look) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style + use<> {
    let thumb = l.text_tertiary();
    move |t, st| {
        let mut s = scrollable::default(t, st);
        let a = match st {
            scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } | scrollable::Status::Hovered { is_horizontal_scrollbar_hovered: true, .. } | scrollable::Status::Dragged { .. } => 0.8,
            scrollable::Status::Hovered { .. } => 0.5,
            scrollable::Status::Active { .. } => 0.3,
        };
        let scroller = scrollable::Scroller { background: Background::Color(Color { a: thumb.a * a, ..thumb }), border: Border { radius: 2.0.into(), ..Border::default() } };
        s.vertical_rail = scrollable::Rail { background: None, border: Border::default(), scroller };
        s.horizontal_rail = s.vertical_rail;
        s
    }
}

/// Esqueleto de carregamento: bloco arredondado no tom do trilho com um brilho correndo (`phase` 0..1).
pub fn skeleton<'a, M: 'a>(l: &Look, phase: f32, w: Length, h: f32) -> Element<'a, M> {
    let base = l.track();
    let shine = mix(base, l.text(), 0.10);
    canvas(Skeleton { phase, base, shine }).width(w).height(h).into()
}

struct Skeleton {
    phase: f32,
    base: Color,
    shine: Color,
}

impl<M> canvas::Program<M> for Skeleton {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        let shape = canvas::Path::rounded_rectangle(Point::ORIGIN, b.size(), RADIUS_CONTROL.into());
        f.fill(&shape, self.base);
        // Faixa de brilho de 120 px que atravessa o bloco de fora a fora.
        let band = 120.0;
        let x = -band + (b.width + 2.0 * band) * self.phase.clamp(0.0, 1.0);
        let grad = canvas::gradient::Linear::new(Point::new(x, 0.0), Point::new(x + band, 0.0))
            .add_stop(0.0, Color { a: 0.0, ..self.shine })
            .add_stop(0.5, self.shine)
            .add_stop(1.0, Color { a: 0.0, ..self.shine });
        f.fill(&shape, grad);
        vec![f.into_geometry()]
    }
}

/// Painel: cartão (margem `PANEL_INSET`) + cabeçalho + linhas. Com corpo, ganha `SPACE_XS` embaixo (o
/// respiro inferior fica igual ao do topo em todos); só cabeçalho, margem vertical `GAP`.
pub fn panel<'a, M: 'a>(l: &Look, header: Element<'a, M>, body: Vec<Element<'a, M>>) -> Element<'a, M> {
    panel_ext(l, header, body, 0.0)
}

/// [`panel`] com `extra` DIPs no fim do corpo: o último painel estica até a base do trilho quando o
/// conteúdo é mais baixo que ele (sem espaço vazio embaixo da coluna).
pub fn panel_ext<'a, M: 'a>(l: &Look, header: Element<'a, M>, body: Vec<Element<'a, M>>, extra: f32) -> Element<'a, M> {
    let empty = body.is_empty() && extra <= 0.0;
    let col = Column::with_children(std::iter::once(header).chain(body));
    let col = if empty { col } else { col.push(Space::new().height(SPACE_XS + extra.max(0.0))) };
    let v = if empty { crate::GAP } else { PANEL_INSET };
    crate::card(l, col).padding([v, PANEL_INSET]).into()
}

/// Cabeçalho de painel (32): ícone (caixa `LIST_LEAD`), título no mesmo x do texto das linhas, meta
/// (legenda) e, à direita, `trailing` (ações/estado).
pub fn header<'a, M: 'a>(l: &Look, i: Icon, title: &'a str, meta: Option<Element<'a, M>>, trailing: Option<Element<'a, M>>) -> Element<'a, M> {
    let mut t = Row::new().push(strong(l, title)).spacing(PAD).align_y(Alignment::Center);
    if let Some(m) = meta {
        t = t.push(m);
    }
    let mut r = Row::new().push(container(icons::icon(i, crate::ICON, l.text_secondary())).center(LIST_LEAD)).push(t).spacing(PAD).align_y(Alignment::Center);
    r = r.push(Space::new().width(Length::Fill));
    if let Some(t) = trailing {
        r = r.push(t);
    }
    line(r, HEADER_H)
}

/// Meta de cabeçalho: legenda simples ("3 ativos").
pub fn meta<'a, M: 'a>(l: &Look, s: impl text::IntoFragment<'a>) -> Element<'a, M> {
    caption(l, s).into()
}

/// Meta de estado (padrão único: bolinha + estado, logo depois do título; a direita fica para ações).
pub fn status<'a, M: 'a>(l: &Look, c: Color, s: impl text::IntoFragment<'a>) -> Element<'a, M> {
    Row::new().push(dot(c, crate::DOT)).push(caption(l, s).wrapping(text::Wrapping::None)).spacing(SPACE_XS + SPACE_XXS).align_y(Alignment::Center).into()
}

/// Uma linha do painel com o recuo padrão e altura `h` (conteúdo centrado na vertical).
pub fn line<'a, M: 'a>(content: impl Into<Element<'a, M>>, h: f32) -> Element<'a, M> {
    container(content).width(Length::Fill).center_y(h).padding([0.0, ROW_PAD]).into()
}

/// Subcabeçalho de grupo dentro do painel (legenda terciária, 24).
pub fn subheader<'a, M: 'a>(l: &Look, label: impl text::IntoFragment<'a>) -> Element<'a, M> {
    line(caption(l, label).color(l.text_tertiary()), 24.0)
}

/// Fio separador (1 px, contorno do cartão) entre blocos do painel.
pub fn divider<'a, M: 'a>(l: &Look) -> Element<'a, M> {
    let c = l.card_stroke();
    container(container(Space::new().width(Length::Fill).height(1)).style(move |_| container::Style { background: Some(Background::Color(c)), ..Default::default() }))
        .padding([SPACE_XS, ROW_PAD])
        .into()
}

/// Esqueleto de `n` linhas de altura `row_h` (mesmo recuo e altura da lista pronta: nada pula).
pub fn skeleton_rows<'a, M: 'a>(l: &Look, phase: f32, n: usize, row_h: f32) -> Vec<Element<'a, M>> {
    (0..n)
        .map(|i| {
            // Larguras variadas (parece conteúdo de verdade).
            let (a, b) = [(3, 2), (2, 3), (4, 1)][i % 3];
            let mut lines = Column::new()
                .push(Row::new().push(skeleton(l, phase, Length::FillPortion(a), 10.0)).push(Space::new().width(Length::FillPortion(b))))
                .spacing(SPACE_XS + SPACE_XXS)
                .width(Length::Fill);
            if row_h >= crate::ROW_H_2 {
                lines = lines.push(Row::new().push(skeleton(l, phase, Length::FillPortion(1), 8.0)).push(Space::new().width(Length::FillPortion(2))));
            }
            let lead = container(skeleton(l, phase, Length::Fixed(12.0), 12.0)).center(LIST_LEAD);
            line(Row::new().push(lead).push(lines).spacing(PAD).align_y(Alignment::Center), row_h)
        })
        .collect()
}

/// Aviso dentro do painel, no formato de uma linha de 2 linhas de texto (mesma grade e altura do
/// esqueleto/lista: nada pula): ícone na caixa `LIST_LEAD`, título e legenda (ou barra), ação à direita.
pub fn notice<'a, M: 'a>(l: &Look, i: Icon, title: impl text::IntoFragment<'a>, desc: Element<'a, M>, action: Option<Element<'a, M>>) -> Element<'a, M> {
    notice_tinted(l, i, l.text_secondary(), title, desc, action)
}

/// `notice` com o ícone na cor do tom (destaque = informação, `caution`, `critical`).
pub fn notice_tinted<'a, M: 'a>(l: &Look, i: Icon, tint: Color, title: impl text::IntoFragment<'a>, desc: Element<'a, M>, action: Option<Element<'a, M>>) -> Element<'a, M> {
    let lead = container(icons::icon(i, crate::ICON, tint)).center(LIST_LEAD);
    let text = Column::new().push(strong(l, title)).push(desc).width(Length::Fill);
    let mut r = Row::new().push(lead).push(text).spacing(PAD).align_y(Alignment::Center);
    if let Some(a) = action {
        r = r.push(a);
    }
    // Altura mínima (a da lista); texto que quebra em ilha estreita faz a linha crescer em vez de vazar.
    let r = Row::new().push(Space::new().width(0).height(crate::ROW_H_2 + SPACE_XS)).push(container(r).padding([SPACE_XS, 0.0]).width(Length::Fill)).align_y(Alignment::Center);
    container(r).width(Length::Fill).padding([0.0, ROW_PAD]).into()
}

/// Largura dos botões de rótulo maior em avisos ("Abrir config", "Tentar de novo").
pub const BUTTON_WIDE_W: f32 = 144.0;

/// Largura dos botões de texto em cabeçalhos e avisos (todos iguais).
pub const BUTTON_W: f32 = 88.0;

/// Como [`BUTTON_W`], para rótulos um pouco maiores ("Turn on", "Reiniciar", "Opções").
pub const BUTTON_MID_W: f32 = BUTTON_W + 16.0;

/// Rótulo + barra indeterminada (ação em curso: "Parando…", "Iniciando…").
pub fn busy<'a, M: 'a>(l: &Look, label: &'a str, phase: f32) -> Element<'a, M> {
    Column::new().push(caption(l, label)).push(crate::indeterminate(l, phase)).spacing(SPACE_XS).width(Length::Fill).into()
}

/// Botão compacto de ação (ícone + rótulo numa linha só, altura `CONTROL_H`). `accent` = principal; `None` = desabilitado.
pub fn action<'a, M: Clone + 'a>(l: &Look, i: Icon, label: &'a str, m: Option<M>, accent: bool) -> button::Button<'a, M> {
    let fg = if m.is_none() { l.text_tertiary() } else if accent { l.on_accent } else { l.text() };
    let content = Row::new().push(icons::icon(i, crate::ICON, fg)).push(crate::body(l, label).color(fg).wrapping(text::Wrapping::None)).spacing(crate::GAP).align_y(Alignment::Center);
    let b = button(container(content).center_x(Length::Fill).center_y(Length::Fill).clip(true)).height(crate::CONTROL_H).padding([0.0, PAD]).on_press_maybe(m);
    if accent { b.style(crate::button_accent(l)) } else { b.style(crate::button_subtle(l, false)) }
}
