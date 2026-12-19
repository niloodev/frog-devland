//! Quadro (Fluent, igual à Dev): barra do topo e colunas que dividem a largura da ilha e
//! vão até o fim da altura (cada uma rola sozinha). Arrastar com fantasma sob o cursor e linha de destaque.
use crate::drag::{self, Grab, Target};
use crate::store::{Board, Column, Priority, Store, Task, Tone, split_title};
use crate::{Edit, ID_INPUT, ID_SEARCH, Msg, Tasks};
use frog_devland_ui::icons::{self, Icon};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::{Column as Col, Row, Space, Stack, button, container, mouse_area, scrollable, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, mouse};

/// Largura mínima da coluna (abaixo disso o quadro rola na horizontal).
pub const COL_MIN: f32 = 260.0;
/// Largura máxima da coluna (poucas colunas numa ilha larga não viram faixas enormes).
const COL_MAX: f32 = 480.0;
/// Espaço entre colunas.
const COL_GAP: f32 = 12.0;
/// Trilho "+ Nova coluna" no fim.
const ADD_RAIL_W: f32 = 40.0;
/// Altura da barra do topo (o cabeçalho do painel usa a mesma: os fios se alinham).
pub const TOP_H: f32 = 52.0;
/// Abaixo desta largura a barra do topo fica compacta.
const TOP_NARROW: f32 = 640.0;
/// Largura da pesquisa.
const SEARCH_W: f32 = 220.0;
/// Margem lateral do conteúdo da ilha (título e colunas alinham nela).
pub const SIDE: f32 = 16.0;
/// Recuo do texto dentro do cartão (o "+ Nova tarefa" alinha com ele).
const CARD_PAD_X: f32 = 12.0;
/// Painel da tarefa: largura mínima e máxima.
const PANEL_MIN: f32 = 420.0;
const PANEL_MAX: f32 = 720.0;

/// Largura do painel da tarefa numa ilha de largura `w` (45%, entre 420 e 720, nunca mais de 60%). Puro.
pub fn panel_width(w: f32) -> f32 {
    (w * 0.45).clamp(PANEL_MIN, PANEL_MAX).min(w * 0.6)
}

/// Largura de cada uma das `n` colunas num quadro de largura `avail` (DIPs): dividem o espaço (menos
/// margens, espaços e o trilho "+"), entre [`COL_MIN`] e 480. Puro.
pub fn col_width(avail: f32, n: usize) -> f32 {
    let n = n.max(1) as f32;
    let usable = avail - 2.0 * SIDE - ADD_RAIL_W - COL_GAP * n;
    (usable / n).clamp(COL_MIN, COL_MAX)
}

/// Índice do tom na paleta do `Look`.
pub fn tone_i(t: Tone) -> usize {
    Tone::ALL.iter().position(|x| *x == t).unwrap_or(0)
}

/// Status (coluna): bolinha do tom + nome, como os grupos do Fluent (sem pílula colorida).
pub fn status<'a>(l: &Look, tone: Tone, label: impl text::IntoFragment<'a>) -> Element<'a, Msg> {
    Row::new().push(ui::dot(l.tone(tone_i(tone)), ui::DOT)).push(ui::strong(l, label).wrapping(text::Wrapping::None)).spacing(ui::GAP).align_y(Alignment::Center).into()
}

/// Chip de etiqueta (raio 4, fundo do tom).
pub fn chip<'a>(l: &Look, tone: Tone, label: impl text::IntoFragment<'a>) -> Element<'a, Msg> {
    let (bg, fg) = (l.tone_tag(tone_i(tone)), l.tone_text());
    container(ui::caption(l, label).color(fg).wrapping(text::Wrapping::None))
        .padding([1, 6])
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CONTROL.into(), ..Border::default() }, ..Default::default() })
        .into()
}

/// Contagem discreta (selo cinza de altura 16, no tom do trilho: aparece também no claro).
fn count<'a>(l: &Look, n: usize) -> Element<'a, Msg> {
    let bg = l.track();
    container(ui::caption(l, n.to_string()).color(l.text_secondary()))
        .center_y(16)
        .padding([0.0, ui::SPACE_XS + 2.0])
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: 8.0.into(), ..Border::default() }, ..Default::default() })
        .into()
}

/// Ícone + legenda (propriedade pequena do cartão).
fn meta<'a>(l: &Look, i: Icon, s: String, c: Color) -> Element<'a, Msg> {
    Row::new().push(icons::icon(i, ui::ICON_SM, c)).push(ui::caption(l, s).color(c).wrapping(text::Wrapping::None)).spacing(ui::SPACE_XS).align_y(Alignment::Center).into()
}

/// Campo de texto sem moldura (edição no lugar), `size` = (tamanho, altura da linha).
pub fn input<'a>(l: &Look, value: &'a str, placeholder: &'a str, size: (f32, f32), strong: bool) -> Element<'a, Msg> {
    let (txt, sec, accent) = (l.text(), l.text_tertiary(), l.accent);
    text_input(placeholder, value)
        .id(iced::widget::Id::new(ID_INPUT))
        .on_input(Msg::Input)
        .on_submit(Msg::Submit)
        .font(if strong { ui::FONT_STRONG } else { ui::FONT })
        .size(size.0)
        .line_height(text::LineHeight::Absolute(size.1.into()))
        .padding(0)
        .style(move |_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: sec,
            placeholder: sec,
            value: txt,
            selection: Color { a: 0.35, ..accent },
        })
        .into()
}

/// Ação secundária "+ …" (estilo link: sem caixa, o texto acende no hover), recuada `pad` à esquerda.
pub fn add_link<'a>(l: &Look, label: &'a str, m: Msg, pad: f32) -> Element<'a, Msg> {
    container(kit::link(l, icons::ADD, label, ui::ROW_H_1, m)).padding(Padding { left: pad, ..Padding::ZERO }).width(Length::Fill).into()
}

/// `hay` contém `needle` (já em minúsculas) sem diferenciar maiúsculas, sem alocar. Puro.
pub fn contains_ci(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.char_indices().any(|(i, _)| {
        let mut h = hay[i..].chars().flat_map(char::to_lowercase);
        needle.chars().all(|n| h.next() == Some(n))
    })
}

/// Tarefa da coluna `c` visível com a pesquisa/filtro atuais.
pub fn visible(t: &Tasks, c: &Column, task: &Task, today: crate::store::Date) -> bool {
    let q = t.query_lc.as_str();
    if !q.is_empty() && !task.key_is(q) && !contains_ci(&task.title, q) && !contains_ci(&task.body, q) {
        return false;
    }
    let f = &t.filter;
    (f.labels.is_empty() || task.labels.iter().any(|l| f.labels.contains(l)))
        && (f.priorities.is_empty() || task.priority.is_some_and(|p| f.priorities.contains(&p)))
        && (!f.late || (!c.is_done() && task.late(today)))
}

/// Esqueleto enquanto lê o arquivo.
pub fn loading<'a>(l: &Look) -> Element<'a, Msg> {
    let cols = (0..3).map(|i| {
        let rows = kit::skeleton_rows(l, 0.0, 2 + i % 2, ui::ROW_H_3);
        container(Col::with_children(rows).spacing(ui::GAP)).width(Length::Fill).padding(8).into()
    });
    container(Row::with_children(cols.collect::<Vec<_>>()).spacing(COL_GAP)).padding(Padding { top: TOP_H + ui::PAD, right: SIDE, bottom: 0.0, left: SIDE }).into()
}

/// Ícone de prioridade.
fn priority_meta<'a>(l: &Look, p: Priority) -> Element<'a, Msg> {
    // Cor do tom só na bandeira: o texto em tom não tem contraste (amarelo/laranja no claro, vermelho no escuro).
    let (ic, tc) = (l.tone(tone_i(p.tone())), l.text_secondary());
    Row::new().push(icons::icon(icons::FLAG, ui::ICON_SM, ic)).push(ui::caption(l, p.label()).color(tc).wrapping(text::Wrapping::None)).spacing(ui::SPACE_XS).align_y(Alignment::Center).into()
}

/// Estado visual de um cartão.
#[derive(Clone, Copy)]
struct CardState {
    /// Fantasma do arrasto (sólido, sem sombra).
    lifted: bool,
    /// Aberto no painel.
    selected: bool,
    /// Numa coluna de concluídas: título e data discretos, sem alerta de prazo.
    done: bool,
    /// Cor do status (tom da coluna): contorno suave em repouso, cheio no hover.
    tone: Color,
}

/// Cartão de uma tarefa (o mesmo desenho no fantasma do arrasto), largura `w`. O hover é uma camada por
/// cima (`widget::hover`): sem mensagem nem `update` a cada cartão cruzado.
fn card<'a>(t: &'a Tasks, l: &Look, b: &'a Board, task: &'a Task, w: f32, st: CardState) -> Element<'a, Msg> {
    let today = t.today();
    let mut body = Col::new().spacing(ui::SPACE_XS).width(Length::Fill);
    // "Cliente - Tarefa": o cliente vira legenda (só exibição) e a tarefa fica com o peso.
    let (client, title) = split_title(&task.title);
    let title = if st.done { ui::body(l, title).color(l.text_secondary()) } else { ui::strong(l, title) }.wrapping(text::Wrapping::WordOrGlyph);
    // A chave (F-12) em legenda discreta no alto, antes do cliente: é o que se cita para as IAs.
    let mut top = Row::new().spacing(ui::SPACE_XS).push(ui::caption(l, task.key()).color(l.text_tertiary()).wrapping(text::Wrapping::None));
    if let Some(c) = client {
        // "F-2 · API": o ponto separa a chave do cliente (em legenda, os dois cinzas quase não se distinguem).
        top = top.push(ui::caption(l, "·").color(l.text_tertiary())).push(ui::caption(l, c));
    }
    body = body.push(Col::new().push(top).push(title));
    let mut props: Vec<Element<'a, Msg>> = Vec::new();
    for lid in &task.labels {
        if let Some(lb) = b.label(*lid) {
            props.push(chip(l, lb.tone, lb.name.as_str()));
        }
    }
    if let Some(p) = task.priority {
        props.push(priority_meta(l, p));
    }
    if let Some(d) = task.due {
        let c = if st.done || d > today { l.text_secondary() } else if d == today { l.caution() } else { l.critical() };
        props.push(meta(l, icons::CALENDAR, d.short(today), c));
    }
    let (done, total) = task.progress();
    if total > 0 {
        let c = if done == total && !st.done { l.accent } else { l.text_secondary() };
        let box_ = if done == total { icons::CHECKBOX_ON } else { icons::CHECKBOX };
        props.push(meta(l, box_, format!("{done}/{total}"), c));
    }
    if !task.body.trim().is_empty() {
        props.push(icons::icon(icons::DOC, ui::ICON_SM, l.text_secondary()).into());
    }
    if !props.is_empty() {
        body = body.push(Row::with_children(props).spacing(ui::GAP).align_y(Alignment::Center).wrap().vertical_spacing(ui::SPACE_XS));
    }
    let col = container(body).padding([ui::GAP, CARD_PAD_X]);
    // Escuro: cartão claro translúcido sobre a coluna rebaixada; claro: branco sólido com sombra curta
    // (o branco translúcido sumiria sobre a coluna branca).
    // Fantasma sem sombra: o tiny-skia só redesenha a caixa + 1 px e a sombra deixava rastro ao mover.
    let (bg, shadow) = match (st.lifted, l.dark) {
        (true, _) => (l.raised(), iced::Shadow::default()),
        (false, true) => (l.control_fill()[0], iced::Shadow::default()),
        (false, false) => (l.raised(), l.shadow(false)),
    };
    // Repouso: tom suave (no claro mais forte: a 45% o amarelo/laranja sumia no branco).
    let rest = if l.dark { 0.45 } else { 0.7 };
    let border = if st.selected { l.accent } else if st.lifted { st.tone } else { Color { a: rest, ..st.tone } };
    let base = container(col)
        .width(w)
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: border }, shadow, ..Default::default() });
    if st.lifted {
        return base.into();
    }
    let (fill, stroke) = (l.subtle_fill()[0], if st.selected { l.accent } else { st.tone });
    let veil = container(Space::new().width(Length::Fill).height(Length::Fill))
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, ..Default::default() });
    iced::widget::hover(base, veil)
}

/// Vão fixo entre itens durante o arrasto; `on` acende a linha de soltar. Tamanho e posição na árvore
/// não mudam com o alvo: inserir a linha empurrava os cartões, o cursor caía noutra zona e piscava.
fn slot<'a>(l: &Look, on: bool, vertical: bool, size: f32) -> Element<'a, Msg> {
    let c = if on { l.accent } else { Color::TRANSPARENT };
    let bar = container(Space::new()).style(move |_| container::Style { background: Some(Background::Color(c)), border: Border { radius: 2.0.into(), ..Border::default() }, ..Default::default() });
    if vertical { container(bar.width(3).height(Length::Fill)).center_x(size).height(Length::Fill).into() } else { container(bar.width(Length::Fill).height(3)).center_y(size).width(Length::Fill).into() }
}

/// Duas zonas (metade de cima/baixo ou esquerda/direita) por cima de `base`: alvo antes/depois.
fn zones<'a>(base: Element<'a, Msg>, before: Target, after: Target, horizontal: bool) -> Element<'a, Msg> {
    let z = |t: Target| -> Element<'a, Msg> { mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_enter(Msg::Drag(drag::Msg::Over(t))).into() };
    let overlay: Element<'a, Msg> = if horizontal { Row::new().push(z(before)).push(z(after)).height(Length::Fill).into() } else { Col::new().push(z(before)).push(z(after)).width(Length::Fill).into() };
    Stack::new().push(base).push(overlay).into()
}

/// Tarefas visíveis de uma coluna, com o índice na coluna.
type Shown<'a> = Vec<(usize, &'a Task)>;

fn column_view<'a>(t: &'a Tasks, l: &Look, b: &'a Board, ci: usize, tasks: Shown<'a>, w: f32) -> Element<'a, Msg> {
    let c = &b.columns[ci];
    let dragging = t.drag.task();
    let open = t.open_id();
    // Cabeçalho: status + contagem; ações no hover. Arrastar pelo cabeçalho move a coluna.
    let name: Element<'a, Msg> = match &t.edit {
        Some(Edit::ColumnName(id, v)) if *id == c.id => Row::new()
            .push(ui::dot(l.tone(tone_i(c.tone)), ui::DOT))
            .push(container(input(l, v, t!("Nome da coluna", "Column name"), ui::BODY, true)).width(Length::Fill))
            .spacing(ui::GAP)
            .align_y(Alignment::Center)
            .into(),
        _ => status(l, c.tone, c.name.as_str()),
    };
    // Nome longo corta dentro da coluna; a largura das ações (hover) fica reservada para não cobrir nada.
    let base = Row::new()
        .push(container(Row::new().push(name).push(count(l, tasks.len())).spacing(ui::GAP).align_y(Alignment::Center)).width(Length::Fill).clip(true))
        .push(Space::new().width(2.0 * kit::ICON_BUTTON))
        .spacing(ui::GAP)
        .align_y(Alignment::Center)
        .height(ui::HEADER_H);
    let actions = Row::new()
        .push(Space::new().width(Length::Fill))
        .push(kit::tip(l, kit::icon_button(l, icons::ADD, l.text_secondary(), Some(Msg::StartEdit(Edit::NewTask(c.id, String::new())))), t!("Nova tarefa", "New task")))
        .push(kit::tip(l, kit::icon_button(l, icons::MORE, l.text_secondary(), Some(Msg::ColumnMenu(c.id))), t!("Opções da coluna", "Column options")))
        .align_y(Alignment::Center)
        .height(ui::HEADER_H);
    let header = mouse_area(iced::widget::hover(container(base).padding([0, 6]), container(actions).padding([0, 2])))
        .on_press(Msg::Drag(drag::Msg::Press(Grab::Column(c.id))))
        .interaction(mouse::Interaction::Grab);
    // Cartões (+ rodapé "Nova tarefa" logo depois do último, como no Trello/Jira).
    let card_w = w - 2.0 * 6.0;
    let tone = l.tone(tone_i(c.tone));
    // Arrastando, os vãos viram `slot`s (mesma altura do espaçamento): a linha só acende, nada se move.
    let mut list = Col::new().spacing(if dragging.is_some() { 0.0 } else { ui::GAP }).width(Length::Fill);
    let target = match t.drag.target {
        Some(Target::Task { col, index }) if col == c.id && dragging.is_some() => Some(index),
        _ => None,
    };
    for (n, (i, task)) in tasks.iter().enumerate() {
        if dragging.is_some() {
            // O 1º vão tem a altura da linha e ocupa a folga de 3 px do topo: começar o arrasto não desloca nada.
            list = list.push(slot(l, target == Some(*i), false, if n == 0 { 3.0 } else { ui::GAP }));
        }
        let st = CardState { lifted: false, selected: open == Some(task.id), done: c.is_done(), tone };
        let mut el = card(t, l, b, task, card_w, st);
        if dragging == Some(task.id) {
            // O original fica apagado no lugar.
            let veil = Color { a: 0.6, ..l.window_bg() };
            el = Stack::new().push(el).push(container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style { background: Some(Background::Color(veil)), border: Border { radius: ui::RADIUS_CARD.into(), ..Border::default() }, ..Default::default() })).into();
        }
        let el: Element<'a, Msg> = mouse_area(el)
            .on_press(Msg::Drag(drag::Msg::Press(Grab::Task(task.id))))
            .on_release(Msg::Drag(drag::Msg::Release))
            .interaction(mouse::Interaction::Pointer)
            .into();
        list = list.push(if dragging.is_some() { zones(el, Target::Task { col: c.id, index: *i }, Target::Task { col: c.id, index: i + 1 }, false) } else { el });
    }
    if dragging.is_some() {
        list = list.push(slot(l, target == Some(c.tasks.len()), false, ui::GAP));
    }
    let footer: Element<'a, Msg> = match &t.edit {
        Some(Edit::NewTask(id, v)) if *id == c.id => {
            // Igual a um cartão novo: só o cursor indica a edição.
            let ([bg, ..], stroke) = (l.control_fill(), l.card_stroke());
            container(input(l, v, t!("Digite um título…", "Type a title…"), ui::BODY, true))
                .padding([ui::GAP, CARD_PAD_X])
                .width(card_w)
                .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, ..Default::default() })
                .into()
        }
        // Arrastando: o resto da coluna é a zona "soltar no fim".
        _ if dragging.is_some() => mouse_area(Space::new().width(Length::Fill).height(ui::ROW_H_1)).on_enter(Msg::Drag(drag::Msg::Over(Target::Task { col: c.id, index: c.tasks.len() }))).into(),
        _ => add_link(l, t!("Nova tarefa", "New task"), Msg::StartEdit(Edit::NewTask(c.id, String::new())), CARD_PAD_X),
    };
    list = list.push(footer);
    let bar = scrollable::Scrollbar::new().width(4).scroller_width(4);
    let top = if dragging.is_some() { 0.0 } else { 3.0 };
    let cards = scrollable(container(list).padding(Padding { top, right: 6.0, bottom: 8.0, left: 6.0 })).direction(scrollable::Direction::Vertical(bar)).height(Length::Fill).style(kit::scroll_style(l));
    let (bg, stroke) = (l.card(), l.card_stroke());
    let col = container(Col::new().push(container(header).padding([2, 2])).push(cards).spacing(ui::SPACE_XS))
        .width(w)
        .height(Length::Fill)
        .padding(Padding { top: 4.0, ..Padding::ZERO })
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, ..Default::default() });
    let el: Element<'a, Msg> = col.into();
    if t.drag.column().is_some() { zones(el, Target::Column { index: ci }, Target::Column { index: ci + 1 }, true) } else { el }
}

/// Barra do topo: quadro (menu), total (`n` visíveis), pesquisa, filtro e "Nova tarefa".
/// Em largura `w` menor que [`TOP_NARROW`], pesquisa menor, sem total e "Nova tarefa" só com o ícone.
fn top_bar<'a>(t: &'a Tasks, l: &Look, b: &'a Board, n: usize, w: f32) -> Element<'a, Msg> {
    let narrow = w < TOP_NARROW;
    let emoji = if b.emoji.is_empty() { "📋" } else { b.emoji.as_str() };
    // Emoji numa caixa fixa centrada: a fonte de emoji tem métricas próprias e subia em relação ao nome.
    // (4 px no topo descem o emoji ~2 px: o centro dele fica no centro das maiúsculas do nome).
    let icon = || container(text(emoji).size(18).line_height(1.0)).center_y(ui::CONTROL_H).padding(Padding { top: 4.0, ..Padding::ZERO });
    let title: Element<'a, Msg> = match &t.edit {
        // Mesmo recuo do botão: o nome não pula ao editar.
        Some(Edit::BoardName(v)) => container(Row::new().push(icon()).push(container(input(l, v, t!("Nome do quadro", "Board name"), ui::SUBTITLE, true)).width(320)).spacing(ui::GAP).align_y(Alignment::Center)).padding([0.0, ui::ROW_PAD]).into(),
        _ => button(Row::new().push(icon()).push(ui::subtitle(l, b.name.as_str()).wrapping(text::Wrapping::None)).push(icons::icon(icons::CHEVRON_DOWN, ui::ICON_SM, l.text_secondary())).spacing(ui::GAP).align_y(Alignment::Center))
            .padding([0.0, ui::ROW_PAD])
            .on_press(Msg::BoardMenu)
            .style(kit::row_style(l))
            .into(),
    };
    let search = kit::search_box(l, &t.query, t!("Pesquisar", "Search"), t.searching, ID_SEARCH, Msg::SearchStart, Msg::SearchInput, Msg::Escape, Msg::SearchClear, if narrow { (w * 0.3).clamp(64.0, SEARCH_W) } else { SEARCH_W });
    let filter_c = if t.filter.active() { l.accent } else { l.text_secondary() };
    let filter = kit::tip(l, kit::icon_button(l, icons::FILTER, filter_c, Some(Msg::FilterMenu)), t!("Filtrar", "Filter"));
    let plus = icons::icon(icons::ADD, ui::ICON_SM, l.on_accent);
    let new: Element<'a, Msg> = if narrow {
        let b = button(container(plus).center(Length::Fill)).padding(0).width(ui::CONTROL_H).height(ui::CONTROL_H).on_press(Msg::NewTop).style(ui::button_accent(l));
        kit::tip(l, b, t!("Nova tarefa", "New task"))
    } else {
        let label = Row::new().push(plus).push(ui::body(l, t!("Nova tarefa", "New task")).color(l.on_accent).wrapping(text::Wrapping::None)).spacing(6).align_y(Alignment::Center);
        button(container(label).center_y(Length::Fill)).padding([0.0, ui::PAD]).height(ui::CONTROL_H).on_press(Msg::NewTop).style(ui::button_accent(l)).into()
    };
    let total = match (t.filtering(), n == 1) {
        (true, true) => t!("{} tarefa no filtro", "{} matching task"),
        (true, false) => t!("{} tarefas no filtro", "{} matching tasks"),
        (false, true) => t!("{} tarefa", "{} task"),
        (false, false) => t!("{} tarefas", "{} tasks"),
    };
    let total = fmt(total, &[&n]);
    // O botão do título tem 8 de recuo interno: a margem fica SIDE − 8 para o texto alinhar com as colunas.
    let total = (!narrow).then(|| ui::caption(l, total).wrapping(text::Wrapping::None));
    // Nome e total cedem (cortam) antes das ações.
    let name = Row::new().push(title).push(total).spacing(ui::GAP).align_y(Alignment::Center);
    Row::new()
        .push(container(name).width(Length::Fill).clip(true))
        .push(search)
        .push(filter)
        .push(new)
        .spacing(ui::GAP)
        .align_y(Alignment::Center)
        .height(TOP_H)
        .padding(Padding { top: 0.0, right: SIDE, bottom: 0.0, left: SIDE - ui::ROW_PAD })
        .into()
}

/// Aviso de pesquisa/filtro sem resultado (senão as colunas zeradas parecem um quadro vazio).
fn no_match<'a>(l: &Look) -> Element<'a, Msg> {
    let clear = button(container(ui::body(l, t!("Limpar", "Clear"))).center(Length::Fill)).padding(0).width(kit::BUTTON_W).height(ui::CONTROL_H).on_press(Msg::ClearAll).style(ui::button_subtle(l, false));
    let n = kit::notice(l, icons::SEARCH, t!("Nada encontrado", "No results"), ui::caption(l, t!("Nenhuma tarefa passa na pesquisa ou no filtro.", "No tasks match the search or filter.")).into(), Some(clear.into()));
    container(n).padding(Padding { top: 0.0, right: SIDE - ui::ROW_PAD, bottom: ui::GAP, left: SIDE - ui::ROW_PAD }).into()
}

/// Trilho "+ Nova coluna" no fim (ou o campo, numa coluna em criação).
fn add_column<'a>(t: &'a Tasks, l: &Look) -> Element<'a, Msg> {
    match &t.edit {
        Some(Edit::NewColumn(v)) => {
            let (bg, stroke) = (l.card(), l.card_stroke());
            container(Col::new().push(input(l, v, t!("Nome da coluna", "Column name"), ui::BODY, true)).height(ui::HEADER_H).align_x(Alignment::Start))
                .padding(Padding { top: 10.0, right: 12.0, bottom: 0.0, left: 12.0 })
                .width(COL_MIN)
                .height(Length::Fill)
                .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, ..Default::default() })
                .into()
        }
        _ => container(kit::tip(l, kit::icon_button(l, icons::ADD, l.text_secondary(), Some(Msg::StartEdit(Edit::NewColumn(String::new())))), t!("Nova coluna", "New column")))
            .width(ADD_RAIL_W)
            .padding(Padding { top: 6.0, ..Padding::ZERO })
            .align_x(Alignment::Center)
            .into(),
    }
}

/// O quadro numa área de largura `w` (a ilha inteira ou o que sobra ao lado do painel).
pub fn view<'a>(t: &'a Tasks, l: &Look, s: &'a Store, w: f32) -> Element<'a, Msg> {
    let Some(b) = s.active_board() else { return loading(l) };
    let col_w = col_width(w, b.columns.len());
    let col_drag = t.drag.column().is_some();
    let target = match t.drag.target {
        Some(Target::Column { index }) if col_drag => Some(index),
        _ => None,
    };
    // Uma varredura só por `view` (a pesquisa lê as descrições inteiras).
    let today = t.today();
    let shown: Vec<Shown<'a>> = b.columns.iter().map(|c| c.tasks.iter().enumerate().filter(|(_, x)| visible(t, c, x, today)).collect()).collect();
    let n: usize = shown.iter().map(Vec::len).sum();
    let mut row = Row::new().height(Length::Fill);
    // Arrastando coluna, há vão também antes da 1ª (tirado da margem): as colunas não se movem.
    for (ci, tasks) in shown.into_iter().enumerate() {
        if ci > 0 || col_drag {
            row = row.push(slot(l, target == Some(ci), true, COL_GAP));
        }
        row = row.push(column_view(t, l, b, ci, tasks, col_w));
    }
    row = row.push(slot(l, target == Some(b.columns.len()), true, COL_GAP));
    row = row.push(add_column(t, l));
    let left = if col_drag { SIDE - COL_GAP } else { SIDE };
    let bar = scrollable::Scrollbar::new().width(4).scroller_width(4);
    let board = scrollable(container(row).padding(Padding { top: 0.0, right: SIDE, bottom: SIDE, left }).height(Length::Fill))
        .direction(scrollable::Direction::Horizontal(bar))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(kit::scroll_style(l));
    let stroke = l.card_stroke();
    let rule = container(Space::new().width(Length::Fill).height(1)).style(move |_| container::Style { background: Some(Background::Color(stroke)), ..Default::default() });
    Col::new()
        .push(top_bar(t, l, b, n, w))
        .push(rule)
        .push(Space::new().height(ui::PAD))
        .push((t.filtering() && n == 0).then(|| no_match(l)))
        .push(board)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Fantasma do arrasto sob o cursor + aviso de erro, por cima de `content`.
pub fn overlay<'a>(t: &'a Tasks, l: &Look, b: &'a Board, content: Element<'a, Msg>) -> Element<'a, Msg> {
    let mut layers = vec![content];
    // O fantasma segue o cursor sem mensagem (`follow`); `pos` só vale antes do 1º movimento.
    let grab = iced::Vector::new(18.0, 14.0);
    let pos = iced::Point::new(t.drag.cursor.x - ui::WIN_PAD - grab.x, t.drag.cursor.y - ui::WIN_PAD - grab.y);
    if let Some(id) = t.drag.task()
        && let Some((c, task)) = b.columns.iter().flat_map(|c| c.tasks.iter().map(move |x| (c, x))).find(|(_, x)| x.id == id)
    {
        let w = col_width(t.board_width(), b.columns.len()) - 12.0;
        let tone = l.tone(tone_i(c.tone));
        layers.push(ui::follow::follow(card(t, l, b, task, w, CardState { lifted: true, selected: false, done: c.is_done(), tone }), grab, pos).into());
    }
    if let Some(id) = t.drag.column()
        && let Some(c) = b.columns.iter().find(|c| c.id == id)
    {
        let (bg, stroke) = (l.raised(), l.stroke());
        let ghost = container(Row::new().push(status(l, c.tone, c.name.as_str())).push(count(l, c.tasks.len())).spacing(ui::GAP).align_y(Alignment::Center))
            .padding([8, 12])
            .width(COL_MIN)
            .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, ..Default::default() });
        layers.push(ui::follow::follow(ghost, grab, pos).into());
    }
    if let Some((e, at)) = &t.error
        && at.elapsed() < std::time::Duration::from_secs(6)
    {
        let (bg, stroke, shadow) = (l.flyout(), l.stroke(), l.shadow(true));
        let toast = container(Row::new().push(icons::icon(icons::WARNING, ui::ICON, l.critical())).push(ui::body(l, e.as_str())).spacing(ui::GAP).align_y(Alignment::Center))
            .padding([8, 12])
            .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, shadow, ..Default::default() });
        layers.push(container(iced::widget::opaque(toast)).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::End).padding(16).into());
    } else if let Some((n, at)) = &t.notice
        && at.elapsed() < std::time::Duration::from_secs(6)
    {
        // Sucesso (arquivou): neutro, com o caminho até a pasta (ela não aparece no quadro).
        let (bg, stroke, shadow) = (l.flyout(), l.stroke(), l.shadow(true));
        let open = kit::link(l, icons::FOLDER_OPEN, t!("Abrir arquivadas", "Open archived"), ui::ROW_H_1, Msg::OpenArchive);
        let row = Row::new().push(icons::icon(icons::PACKAGE, ui::ICON, l.text_secondary())).push(ui::body(l, n.as_str())).push(open).spacing(ui::GAP).align_y(Alignment::Center);
        let toast = container(row)
            .padding([ui::GAP, 12.0])
            .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, shadow, ..Default::default() });
        layers.push(container(iced::widget::opaque(toast)).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::End).padding(16).into());
    }
    Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_ignores_case() {
        assert!(super::contains_ci("Servidor MCP local", "mcp"));
        assert!(super::contains_ci("AÇÃO", "ação"));
        assert!(!super::contains_ci("abc", "abd"));
    }

    #[test]
    fn columns_share_the_width() {
        // 3 colunas numa ilha de 1400: dividem (≈ 431 cada); 10 colunas: mínimo de 260 (rola).
        let w = super::col_width(1400.0, 3);
        assert!((w - 430.67).abs() < 0.1, "{w}");
        assert_eq!(super::col_width(1400.0, 10), super::COL_MIN);
        assert_eq!(super::col_width(4000.0, 1), 480.0);
        // Painel: 45% entre 420 e 720, nunca mais de 60% da ilha.
        assert_eq!(super::panel_width(1400.0), 630.0);
        assert_eq!(super::panel_width(600.0), 360.0);
    }
}
