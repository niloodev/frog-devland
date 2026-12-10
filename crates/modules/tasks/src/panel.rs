//! Painel da tarefa (à direita do quadro): cabeçalho fixo (status, excluir,
//! fechar) e, rolando, título grande, propriedades (status, prioridade, etiquetas, entrega, criada),
//! checklist e descrição em Markdown (clique edita).
use crate::board::{chip, input, status};
use crate::store::{Board, Date, Store, Task, days_in_month};
use crate::{Edit, HOLD, ID_BODY, Msg, Tasks, md};
use frog_devland_ui::icons::{self, Icon};
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::{Column as Col, Row, Space, Stack, button, container, mouse_area, text, text_editor};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, mouse};

/// Coluna dos rótulos das propriedades.
const LABEL_W: f32 = 136.0;
/// Margem interna do painel.
const PAD_X: f32 = 24.0;
/// Id da rolagem do painel.
pub const ID_PANEL: &str = "tasks-panel";

const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];

/// "10 de dezembro de 2026".
fn long(d: Date) -> String {
    format!("{} de {} de {}", d.d, MONTHS[usize::from(d.m - 1)], d.y)
}

fn empty<'a>(l: &Look) -> Element<'a, Msg> {
    ui::body(l, "Vazio").color(l.text_tertiary()).into()
}

/// Linha de propriedade: rótulo (ícone + legenda) e valor clicável.
fn prop<'a>(l: &Look, i: Icon, label: &'a str, value: Element<'a, Msg>, m: Option<Msg>) -> Element<'a, Msg> {
    let lab = Row::new().push(icons::icon(i, ui::ICON, l.text_tertiary())).push(ui::body(l, label).color(l.text_secondary())).spacing(ui::GAP).align_y(Alignment::Center).width(LABEL_W);
    let val: Element<'a, Msg> = match m {
        Some(m) => button(container(value).center_y(Length::Fill)).width(Length::Fill).height(34).padding([0, 8]).on_press(m).style(kit::row_style(l)).into(),
        None => container(value).center_y(34).padding([0, 8]).into(),
    };
    Row::new().push(container(lab).padding([0, 4])).push(val).align_y(Alignment::Center).into()
}

fn calendar<'a>(t: &'a Tasks, l: &Look, task: &Task) -> Element<'a, Msg> {
    let Some((y, m)) = t.cal else { return Space::new().into() };
    let today = t.today();
    let first = Date::new(y, m, 1).unwrap_or(today);
    let lead = usize::from(first.weekday());
    let n = usize::from(days_in_month(y, m));
    let mut grid = Col::new().spacing(2);
    let mut week = Row::new().spacing(2);
    for w in ["D", "S", "T", "Q", "Q", "S", "S"] {
        week = week.push(container(ui::caption(l, w).color(l.text_tertiary())).center_x(34).height(20));
    }
    grid = grid.push(week);
    let (accent, on_accent, txt) = (l.accent, l.on_accent, l.text());
    let mut week = Row::new().spacing(2);
    for cell in 0..42 {
        let day = cell as i64 - lead as i64 + 1;
        let el: Element<'a, Msg> = if day >= 1 && day <= n as i64 {
            let d = Date::new(y, m, day as u8).unwrap_or(today);
            let sel = task.due == Some(d);
            let is_today = d == today;
            let fg = if sel { on_accent } else { txt };
            let [hover, _] = l.subtle_fill();
            button(container(ui::caption(l, day.to_string()).color(fg)).center(Length::Fill))
                .width(34)
                .height(28)
                .padding(0)
                .on_press(Msg::DuePick(Some(d)))
                .style(move |_, st| button::Style {
                    background: if sel { Some(Background::Color(accent)) } else { matches!(st, button::Status::Hovered).then_some(Background::Color(hover)) },
                    border: Border { radius: ui::RADIUS_CONTROL.into(), width: if is_today && !sel { 1.0 } else { 0.0 }, color: accent },
                    text_color: fg,
                    ..button::Style::default()
                })
                .into()
        } else {
            Space::new().width(34).height(28).into()
        };
        week = week.push(el);
        if cell % 7 == 6 {
            grid = grid.push(week);
            week = Row::new().spacing(2);
            if day >= n as i64 {
                break;
            }
        }
    }
    let head = Row::new()
        .push(ui::strong(l, format!("{} {y}", MONTHS[usize::from(m - 1)])))
        .push(Space::new().width(Length::Fill))
        .push(kit::icon_button(l, icons::CHEVRON_UP, l.text_secondary(), Some(Msg::DueMonth(-1))))
        .push(kit::icon_button(l, icons::CHEVRON_DOWN, l.text_secondary(), Some(Msg::DueMonth(1))))
        .align_y(Alignment::Center);
    // Próxima segunda (0 = domingo).
    let delta = (8 - i64::from(today.weekday())) % 7;
    let monday = today.plus_days(if delta == 0 { 7 } else { delta });
    let quick = Row::new()
        .push(kit::chip(l, "Hoje", false, Some(Msg::DuePick(Some(today)))))
        .push(kit::chip(l, "Amanhã", false, Some(Msg::DuePick(Some(today.plus_days(1))))))
        .push(kit::chip(l, "Próx. semana", false, Some(Msg::DuePick(Some(monday)))))
        .push(Space::new().width(Length::Fill))
        .push(kit::chip(l, "Limpar", false, task.due.map(|_| Msg::DuePick(None))))
        .spacing(6);
    let (bg, stroke, shadow) = (l.flyout(), l.stroke(), l.shadow(true));
    let card = container(Col::new().push(head).push(grid).push(quick).spacing(ui::GAP))
        .padding(12)
        .width(2.0 * 12.0 + 7.0 * 34.0 + 6.0 * 2.0)
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, shadow, ..Default::default() });
    container(card).padding(Padding { top: 4.0, right: 0.0, bottom: 8.0, left: LABEL_W + 4.0 }).into()
}

fn props<'a>(t: &'a Tasks, l: &Look, b: &'a Board, ci: usize, task: &'a Task) -> Element<'a, Msg> {
    let today = t.today();
    let col = &b.columns[ci];
    let mut rows = Col::new();
    rows = rows.push(prop(l, icons::STATUS, "Status", status(l, col.tone, col.name.as_str()), Some(Msg::StatusMenu)));
    let pr: Element<'a, Msg> = match task.priority {
        Some(p) => Row::new().push(icons::icon(icons::FLAG, ui::ICON_SM, l.tone(crate::board::tone_i(p.tone())))).push(chip(l, p.tone(), p.label())).spacing(6).align_y(Alignment::Center).into(),
        None => empty(l),
    };
    rows = rows.push(prop(l, icons::FLAG, "Prioridade", pr, Some(Msg::PriorityMenu)));
    let labels: Vec<Element<'a, Msg>> = task.labels.iter().filter_map(|id| b.label(*id)).map(|lb| chip(l, lb.tone, lb.name.as_str())).collect();
    let lv: Element<'a, Msg> = if labels.is_empty() { empty(l) } else { Row::with_children(labels).spacing(6).wrap().vertical_spacing(4).into() };
    rows = rows.push(prop(l, icons::TAG, "Etiquetas", lv, Some(Msg::LabelsMenu)));
    if let Some(Edit::NewLabel(v)) = &t.edit {
        let field = Row::new().push(icons::icon(icons::ADD, ui::ICON_SM, l.text_tertiary())).push(input(l, v, "Nome da etiqueta (Enter cria)", ui::BODY, false)).spacing(ui::GAP).align_y(Alignment::Center);
        rows = rows.push(container(field).padding(Padding { top: 2.0, right: 8.0, bottom: 6.0, left: LABEL_W + 12.0 }));
    }
    let due: Element<'a, Msg> = match task.due {
        Some(d) => {
            let (c, extra) = if d < today { (l.critical(), " · atrasada") } else if d == today { (l.caution(), " · hoje") } else { (l.text(), "") };
            ui::body(l, format!("{}{extra}", long(d))).color(c).into()
        }
        None => empty(l),
    };
    rows = rows.push(prop(l, icons::CALENDAR, "Entrega", due, Some(Msg::DueToggle)));
    rows = rows.push(calendar(t, l, task));
    if task.created > 0 {
        let d = Date::from_days((task.created / 86_400) as i64);
        rows = rows.push(prop(l, icons::INFO, "Criada", ui::body(l, long(d)).color(l.text_secondary()).into(), None));
    }
    rows.into()
}

fn checklist<'a>(t: &'a Tasks, l: &Look, task: &'a Task) -> Element<'a, Msg> {
    let (done, total) = task.progress();
    let mut head = Row::new().push(icons::icon(icons::CHECKBOX_ON, ui::ICON, l.text_secondary())).push(ui::strong(l, "Checklist")).spacing(ui::GAP).align_y(Alignment::Center);
    if total > 0 {
        head = head.push(ui::caption(l, format!("{done}/{total}")).color(l.text_tertiary())).push(Space::new().width(Length::Fill)).push(container(kit::bar(l, done as f32 / total as f32, l.accent)).width(140));
    }
    let mut col = Col::new().push(container(head).height(ui::HEADER_H).center_y(ui::HEADER_H).padding([0, 4])).spacing(2);
    for c in &task.checklist {
        let (icon, ic) = if c.done { (icons::CHECKBOX_ON, l.accent) } else { (icons::CHECKBOX, l.text_secondary()) };
        let toggle = kit::icon_button(l, icon, ic, Some(Msg::Apply(crate::store::Op::UpdateCheck { task: task.id, check: c.id, text: None, done: Some(!c.done) })));
        let label: Element<'a, Msg> = match &t.edit {
            Some(Edit::Check(id, v)) if *id == c.id => container(input(l, v, "Item", ui::BODY, false)).padding([0, 8]).center_y(ui::ROW_H_1).width(Length::Fill).into(),
            _ => button(container(ui::body(l, c.text.as_str()).color(if c.done { l.text_tertiary() } else { l.text() })).center_y(Length::Fill))
                .width(Length::Fill)
                .height(ui::ROW_H_1)
                .padding([0, 8])
                .on_press(Msg::StartEdit(Edit::Check(c.id, c.text.clone())))
                .style(kit::row_style(l))
                .into(),
        };
        let del = Row::new().push(Space::new().width(Length::Fill)).push(kit::tip(l, kit::icon_button(l, icons::CLOSE, l.text_tertiary(), Some(Msg::Apply(crate::store::Op::DeleteCheck { task: task.id, check: c.id }))), "Remover item")).align_y(Alignment::Center).height(ui::ROW_H_1);
        col = col.push(Row::new().push(toggle).push(iced::widget::hover(label, del)).spacing(ui::SPACE_XS).align_y(Alignment::Center));
    }
    let add: Element<'a, Msg> = match &t.edit {
        Some(Edit::NewCheck(v)) => Row::new()
            .push(container(icons::icon(icons::CHECKBOX, ui::ICON, l.text_tertiary())).center(kit::ICON_BUTTON))
            .push(container(input(l, v, "Novo item (Enter adiciona, Esc fecha)", ui::BODY, false)).padding([0, 8]).center_y(ui::ROW_H_1).width(Length::Fill))
            .spacing(ui::SPACE_XS)
            .align_y(Alignment::Center)
            .into(),
        // Ícone na caixa do botão de marcar e texto no recuo do rótulo dos itens: tudo alinha.
        _ => button(
            Row::<Msg>::new()
                .push(container(icons::glyph(icons::ADD, ui::ICON)).center(kit::ICON_BUTTON))
                .push(container(text("Adicionar item").size(ui::BODY.0).line_height(text::LineHeight::Absolute(ui::BODY.1.into())).font(ui::FONT)).padding([0.0, ui::ROW_PAD]))
                .spacing(ui::SPACE_XS)
                .align_y(Alignment::Center),
        )
        .height(ui::ROW_H_1)
        .padding(0)
        .on_press(Msg::StartEdit(Edit::NewCheck(String::new())))
        .style(kit::link_style(l))
        .into(),
    };
    col = col.push(add);
    col.into()
}

fn description<'a>(t: &'a Tasks, l: &Look, task: &'a Task) -> Element<'a, Msg> {
    let editing = t.body.is_some();
    let mut head = Row::new().push(icons::icon(icons::TEXT, ui::ICON, l.text_secondary())).push(ui::strong(l, "Descrição")).spacing(ui::GAP).align_y(Alignment::Center).push(Space::new().width(Length::Fill));
    if editing {
        head = head.push(ui::caption(l, "Markdown · Ctrl+V cola imagem · Esc conclui").color(l.text_tertiary()));
        head = head.push(button(container(ui::body(l, "Concluir").color(l.on_accent)).center_y(Length::Fill)).height(ui::CONTROL_H).padding([0.0, ui::PAD]).on_press(Msg::BodyDone).style(ui::button_accent(l)));
    } else {
        head = head.push(kit::tip(l, kit::icon_button(l, icons::EDIT, l.text_secondary(), Some(Msg::BodyEdit)), "Editar descrição"));
    }
    let head = container(head).height(ui::HEADER_H).center_y(ui::HEADER_H).padding([0, 4]);
    let body: Element<'a, Msg> = if let Some(c) = &t.body {
        let (bg, accent, txt, sec) = (l.control_fill()[0], l.accent, l.text(), l.text_tertiary());
        text_editor(c)
            .id(iced::widget::Id::new(ID_BODY))
            .on_action(Msg::Body)
            .placeholder("Escreva em Markdown: # título, **negrito**, - lista, - [ ] tarefa, `código`…")
            .font(ui::FONT)
            .size(ui::BODY.0)
            .line_height(text::LineHeight::Absolute(ui::BODY.1.into()))
            .padding(12)
            .height(Length::Shrink)
            .style(move |_, _| text_editor::Style { background: Background::Color(bg), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: accent }, placeholder: sec, value: txt, selection: Color { a: 0.35, ..accent } })
            .into()
    } else if task.body.trim().is_empty() {
        button(container(ui::body(l, "Clique para escrever uma descrição. Markdown e imagens coladas (Ctrl+V) funcionam.").color(l.text_tertiary())).padding([10, 8]))
            .width(Length::Fill)
            .padding(0)
            .on_press(Msg::BodyEdit)
            .style(kit::row_style(l))
            .into()
    } else {
        let viewer = md::Md { images: &t.images, track: l.track() };
        let view = iced::widget::markdown::view_with(t.md.items(), md::settings(l), &viewer);
        mouse_area(container(view).padding([4, 8]).width(Length::Fill)).on_press(Msg::BodyEdit).interaction(mouse::Interaction::Text).into()
    };
    Col::new().push(head).push(body).spacing(ui::SPACE_XS).into()
}

/// Botão "segure para excluir" (preenche em 0,9 s).
fn hold_delete<'a>(t: &'a Tasks, l: &Look) -> Element<'a, Msg> {
    let frac = t.hold.map_or(0.0, |s| s.elapsed().as_secs_f32() / HOLD.as_secs_f32());
    let c = l.critical();
    let face = Row::new().push(icons::icon(icons::DELETE, ui::ICON_SM, c)).push(ui::caption(l, "Segure para excluir").color(c)).spacing(6).align_y(Alignment::Center);
    let inner = Stack::new().push(ui::fill_progress(frac, c)).push(container(face).center(Length::Fill));
    let el = container(inner).width(150).height(ui::CONTROL_H).style(ui::control_surface(l, t.hold.is_some()));
    mouse_area(el).on_press(Msg::HoldStart).on_release(Msg::HoldEnd).on_exit(Msg::HoldEnd).interaction(mouse::Interaction::Pointer).into()
}

/// O painel da tarefa `id`, largura `w`.
pub fn view<'a>(t: &'a Tasks, l: &Look, s: &'a Store, id: u64, w: f32) -> Element<'a, Msg> {
    let (Some((bi, ci, _)), Some(task)) = (s.task_pos(id), s.task(id)) else { return Space::new().into() };
    let b = &s.boards[bi];
    let col = &b.columns[ci];
    // Cabeçalho fixo: onde a tarefa está (abre o menu de status), excluir e fechar.
    let where_ = button(status(l, col.tone, col.name.as_str())).padding([4, 8]).on_press(Msg::StatusMenu).style(kit::row_style(l));
    let close = kit::tip(l, kit::icon_button(l, icons::CLOSE, l.text_secondary(), Some(Msg::Back)), "Fechar");
    let head = Row::new()
        .push(where_)
        .push(Space::new().width(Length::Fill))
        .push(hold_delete(t, l))
        .push(close)
        .spacing(ui::GAP)
        .align_y(Alignment::Center)
        // Mesma altura da barra do topo + pivot do quadro: o fio de baixo continua o do quadro.
        .height(crate::board::TOP_H + crate::board::PIVOT_H)
        .padding(Padding { top: 0.0, right: PAD_X - ui::ROW_PAD, bottom: 0.0, left: PAD_X - ui::ROW_PAD });
    let title: Element<'a, Msg> = match &t.edit {
        // Mesmo recuo do botão: o título não pula ao editar.
        Some(Edit::Title(v)) => container(input(l, v, "Sem título", ui::TITLE, true)).padding([2, 4]).into(),
        _ => button(ui::title(l, task.title.as_str()).wrapping(text::Wrapping::WordOrGlyph)).padding([2, 4]).on_press(Msg::StartEdit(Edit::Title(task.title.clone()))).style(kit::row_style(l)).width(Length::Fill).into(),
    };
    let stroke = l.card_stroke();
    let rule = move || container(Space::new().width(Length::Fill).height(1)).style(move |_| container::Style { background: Some(Background::Color(stroke)), ..Default::default() });
    let body = Col::new()
        .push(title)
        .push(Space::new().height(ui::PAD))
        .push(props(t, l, b, ci, task))
        .push(container(rule()).padding([ui::PAD, 0.0]))
        .push(checklist(t, l, task))
        .push(container(rule()).padding([ui::PAD, 0.0]))
        .push(description(t, l, task))
        .push(Space::new().height(48));
    let page = container(body).padding(Padding { top: 16.0, right: PAD_X - 4.0, bottom: 0.0, left: PAD_X - 4.0 }).width(Length::Fill);
    let scroll = iced::widget::scrollable(page)
        .id(iced::widget::Id::new(ID_PANEL))
        .direction(iced::widget::scrollable::Direction::Vertical(iced::widget::scrollable::Scrollbar::new().width(4).scroller_width(4)))
        .height(Length::Fill)
        .style(kit::scroll_style(l));
    let (bg, divider) = (l.window_bg(), l.card_stroke());
    let panel = container(Col::new().push(head).push(rule()).push(scroll).width(Length::Fill).height(Length::Fill)).width(w).height(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        ..Default::default()
    });
    let line = container(Space::new().width(1).height(Length::Fill)).style(move |_| container::Style { background: Some(Background::Color(divider)), ..Default::default() });
    Row::new().push(line).push(panel).height(Length::Fill).into()
}
