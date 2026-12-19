//! Painel da tarefa (à direita do quadro): cabeçalho fixo (status, excluir,
//! fechar) e, rolando, título grande, propriedades (prioridade, etiquetas, entrega, criada),
//! checklist e descrição em Markdown (clique edita).
use crate::board::{chip, input, status};
use crate::store::{Board, Date, Store, Task, days_in_month};
use crate::{Edit, HOLD, ID_BODY, Msg, Tasks, md};
use frog_devland_ui::icons::{self, Icon};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::{Column as Col, Row, Space, Stack, button, container, mouse_area, text, text_editor};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, mouse};

/// Coluna dos rótulos das propriedades.
const LABEL_W: f32 = 136.0;
/// Margem interna do painel.
const PAD_X: f32 = 24.0;
/// Largura de um dia no calendário.
const DAY_W: f32 = 36.0;
/// Abaixo desta largura o "segure para excluir" vira só o ícone (conta a chave F-n; o Arquivar soma em `view`).
const HEAD_NARROW: f32 = 440.0;
/// Id da rolagem do painel.
pub const ID_PANEL: &str = "tasks-panel";

/// Nome do mês `m` (1..=12) no idioma da interface.
fn month(m: u8) -> &'static str {
    match m {
        1 => t!("janeiro", "January"),
        2 => t!("fevereiro", "February"),
        3 => t!("março", "March"),
        4 => t!("abril", "April"),
        5 => t!("maio", "May"),
        6 => t!("junho", "June"),
        7 => t!("julho", "July"),
        8 => t!("agosto", "August"),
        9 => t!("setembro", "September"),
        10 => t!("outubro", "October"),
        11 => t!("novembro", "November"),
        _ => t!("dezembro", "December"),
    }
}

/// "10 de dezembro de 2026" ("December 10, 2026": em inglês a ordem muda).
fn long(d: Date) -> String {
    if frog_devland_i18n::lang() == frog_devland_i18n::Lang::En { format!("{} {}, {}", month(d.m), d.d, d.y) } else { fmt("{} de {} de {}", &[&d.d, &month(d.m), &d.y]) }
}

fn empty<'a>(l: &Look) -> Element<'a, Msg> {
    ui::body(l, t!("Vazio", "Empty")).color(l.text_tertiary()).into()
}

/// Linha de propriedade: rótulo (ícone + legenda) e valor clicável.
fn prop<'a>(l: &Look, i: Icon, label: &'a str, value: Element<'a, Msg>, m: Option<Msg>) -> Element<'a, Msg> {
    let lab = Row::new().push(icons::icon(i, ui::ICON, l.text_tertiary())).push(ui::body(l, label).color(l.text_secondary())).spacing(ui::GAP).align_y(Alignment::Center).width(LABEL_W);
    let val: Element<'a, Msg> = match m {
        Some(m) => button(container(value).center_y(Length::Fill)).width(Length::Fill).height(ui::ROW_H_1).padding([0, 8]).on_press(m).style(kit::row_style(l)).into(),
        None => container(value).center_y(ui::ROW_H_1).padding([0, 8]).into(),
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
    for w in [t!("D", "S"), t!("S", "M"), t!("T", "T"), t!("Q", "W"), t!("Q", "T"), t!("S", "F"), t!("S", "S")] {
        week = week.push(container(ui::caption(l, w).color(l.text_tertiary())).center_x(DAY_W).height(20));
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
                .width(DAY_W)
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
            Space::new().width(DAY_W).height(28).into()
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
        .push(ui::strong(l, format!("{} {y}", month(m))))
        .push(Space::new().width(Length::Fill))
        .push(kit::tip(l, kit::icon_button(l, icons::CHEVRON_UP, l.text_secondary(), Some(Msg::DueMonth(-1))), t!("Mês anterior", "Previous month")))
        .push(kit::tip(l, kit::icon_button(l, icons::CHEVRON_DOWN, l.text_secondary(), Some(Msg::DueMonth(1))), t!("Próximo mês", "Next month")))
        .align_y(Alignment::Center);
    // Próxima segunda (0 = domingo).
    let delta = (8 - i64::from(today.weekday())) % 7;
    let monday = today.plus_days(if delta == 0 { 7 } else { delta });
    let quick = Row::new()
        .push(kit::chip(l, t!("Hoje", "Today"), false, Some(Msg::DuePick(Some(today)))))
        .push(kit::chip(l, t!("Amanhã", "Tomorrow"), false, Some(Msg::DuePick(Some(today.plus_days(1))))))
        .push(kit::chip(l, t!("Próx. semana", "Next week"), false, Some(Msg::DuePick(Some(monday)))))
        .push(Space::new().width(Length::Fill))
        .push(kit::chip(l, t!("Limpar", "Clear"), false, task.due.map(|_| Msg::DuePick(None))))
        .spacing(6);
    let (bg, stroke, shadow) = (l.flyout(), l.stroke(), l.shadow(true));
    let card = container(Col::new().push(head).push(grid).push(quick).spacing(ui::GAP))
        .padding(12)
        .width(2.0 * ui::PAD + 7.0 * DAY_W + 6.0 * 2.0)
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, shadow, ..Default::default() });
    container(card).padding(Padding { top: 4.0, right: 0.0, bottom: 8.0, left: LABEL_W + 4.0 }).into()
}

fn props<'a>(t: &'a Tasks, l: &Look, b: &'a Board, ci: usize, task: &'a Task) -> Element<'a, Msg> {
    let today = t.today();
    let mut rows = Col::new();
    let pr: Element<'a, Msg> = match task.priority {
        // Só o chip: a bandeira já está no rótulo da linha.
        Some(p) => chip(l, p.tone(), p.label()),
        None => empty(l),
    };
    rows = rows.push(prop(l, icons::FLAG, t!("Prioridade", "Priority"), pr, Some(Msg::PriorityMenu)));
    let labels: Vec<Element<'a, Msg>> = task.labels.iter().filter_map(|id| b.label(*id)).map(|lb| chip(l, lb.tone, lb.name.as_str())).collect();
    let lv: Element<'a, Msg> = if labels.is_empty() { empty(l) } else { Row::with_children(labels).spacing(6).wrap().vertical_spacing(4).into() };
    rows = rows.push(prop(l, icons::TAG, t!("Etiquetas", "Labels"), lv, Some(Msg::LabelsMenu)));
    if let Some(Edit::NewLabel(v)) = &t.edit {
        let field = Row::new().push(icons::icon(icons::ADD, ui::ICON_SM, l.text_tertiary())).push(input(l, v, t!("Nome da etiqueta (Enter cria)", "Label name (Enter creates)"), ui::BODY, false)).spacing(ui::GAP).align_y(Alignment::Center);
        rows = rows.push(container(field).padding(Padding { top: 2.0, right: 8.0, bottom: 6.0, left: LABEL_W + 12.0 }));
    }
    let due: Element<'a, Msg> = match task.due {
        Some(d) => {
            let (c, extra) = if b.columns[ci].is_done() { (l.text(), "") } else if d < today { (l.critical(), t!(" · atrasada", " · overdue")) } else if d == today { (l.caution(), t!(" · hoje", " · today")) } else { (l.text(), "") };
            ui::body(l, format!("{}{extra}", long(d))).color(c).into()
        }
        None => empty(l),
    };
    rows = rows.push(prop(l, icons::CALENDAR, t!("Entrega", "Due date"), due, Some(Msg::DueToggle)));
    rows = rows.push(calendar(t, l, task));
    if task.created > 0 {
        let d = crate::local_date(task.created);
        rows = rows.push(prop(l, icons::INFO, t!("Criada", "Created"), ui::body(l, long(d)).color(l.text_secondary()).into(), None));
    }
    rows.into()
}

/// Respiro vertical de um item: com uma linha de texto, dá `ROW_H_1`.
const CHECK_PAD_Y: f32 = (ui::ROW_H_1 - ui::BODY.1) / 2.0;

fn checklist<'a>(t: &'a Tasks, l: &Look, task: &'a Task) -> Element<'a, Msg> {
    let (done, total) = task.progress();
    let mut head = Row::new().push(icons::icon(icons::TASKS, ui::ICON, l.text_secondary())).push(ui::strong(l, "Checklist")).spacing(ui::GAP).align_y(Alignment::Center);
    if total > 0 {
        head = head.push(ui::caption(l, format!("{done}/{total}")).color(l.text_tertiary())).push(Space::new().width(Length::Fill)).push(container(kit::bar(l, done as f32 / total as f32, l.accent)).width(140));
    }
    let mut col = Col::new().push(container(head).height(ui::HEADER_H).center_y(ui::HEADER_H).padding([0, 4])).spacing(2);
    for c in &task.checklist {
        let (icon, ic) = if c.done { (icons::CHECKBOX_ON, l.accent) } else { (icons::CHECKBOX, l.text_secondary()) };
        let toggle = kit::icon_button(l, icon, ic, Some(Msg::Apply(crate::store::Op::UpdateCheck { task: task.id, check: c.id, text: None, done: Some(!c.done) })));
        let label: Element<'a, Msg> = match &t.edit {
            Some(Edit::Check(id, v)) if *id == c.id => container(input(l, v, "Item", ui::BODY, false)).padding([0, 8]).center_y(ui::ROW_H_1).width(Length::Fill).into(),
            // Texto longo quebra e a linha cresce (uma linha = `ROW_H_1`); à direita, o espaço do ✕.
            _ => button(ui::body(l, c.text.as_str()).color(if c.done { l.text_tertiary() } else { l.text() }).wrapping(text::Wrapping::WordOrGlyph))
                .width(Length::Fill)
                .padding(Padding { top: CHECK_PAD_Y, right: kit::ICON_BUTTON, bottom: CHECK_PAD_Y, left: ui::ROW_PAD })
                .on_press(Msg::StartEdit(Edit::Check(c.id, c.text.clone())))
                .style(kit::row_style(l))
                .into(),
        };
        let del = Row::new().push(Space::new().width(Length::Fill)).push(kit::tip(l, kit::icon_button(l, icons::CLOSE, l.text_tertiary(), Some(Msg::Apply(crate::store::Op::DeleteCheck { task: task.id, check: c.id }))), t!("Remover item", "Remove item"))).align_y(Alignment::Center).height(ui::ROW_H_1);
        // Caixa e ✕ na altura da 1ª linha.
        col = col.push(Row::new().push(container(toggle).center_y(ui::ROW_H_1)).push(iced::widget::hover(label, del)).spacing(ui::SPACE_XS));
    }
    let add: Element<'a, Msg> = match &t.edit {
        Some(Edit::NewCheck(v)) => Row::new()
            .push(container(icons::icon(icons::CHECKBOX, ui::ICON, l.text_tertiary())).center(kit::ICON_BUTTON))
            .push(container(input(l, v, t!("Novo item (Enter adiciona, Esc fecha)", "New item (Enter adds, Esc closes)"), ui::BODY, false)).padding([0, 8]).center_y(ui::ROW_H_1).width(Length::Fill))
            .spacing(ui::SPACE_XS)
            .align_y(Alignment::Center)
            .into(),
        // Ícone na caixa do botão de marcar e texto no recuo do rótulo dos itens: tudo alinha.
        _ => button(
            Row::<Msg>::new()
                .push(container(icons::glyph(icons::ADD, ui::ICON)).center(kit::ICON_BUTTON))
                .push(container(text(t!("Adicionar item", "Add item")).size(ui::BODY.0).line_height(text::LineHeight::Absolute(ui::BODY.1.into())).font(ui::FONT)).padding([0.0, ui::ROW_PAD]))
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
    let mut head = Row::new().push(icons::icon(icons::DOC, ui::ICON, l.text_secondary())).push(ui::strong(l, t!("Descrição", "Description"))).spacing(ui::GAP).align_y(Alignment::Center).push(Space::new().width(Length::Fill));
    if editing {
        head = head.push(ui::caption(l, t!("Markdown · Ctrl+V cola imagem · Esc conclui", "Markdown · Ctrl+V pastes an image · Esc finishes")).color(l.text_tertiary()));
        head = head.push(button(container(ui::body(l, t!("Concluir", "Done")).color(l.on_accent)).center_y(Length::Fill)).height(ui::CONTROL_H).padding([0.0, ui::PAD]).on_press(Msg::BodyDone).style(ui::button_accent(l)));
    } else {
        head = head.push(kit::tip(l, kit::icon_button(l, icons::EDIT, l.text_secondary(), Some(Msg::BodyEdit)), t!("Editar descrição", "Edit description")));
    }
    let head = container(head).height(ui::HEADER_H).center_y(ui::HEADER_H).padding([0, 4]);
    let body: Element<'a, Msg> = if let Some(c) = &t.body {
        let (bg, accent, txt, sec) = (l.control_fill()[0], l.accent, l.text(), l.text_tertiary());
        text_editor(c)
            .id(iced::widget::Id::new(ID_BODY))
            .on_action(Msg::Body)
            .placeholder(t!("Escreva em Markdown: # título, **negrito**, - lista, - [ ] tarefa, `código`…", "Write in Markdown: # heading, **bold**, - list, - [ ] task, `code`…"))
            .font(ui::FONT)
            .size(ui::BODY.0)
            .line_height(text::LineHeight::Absolute(ui::BODY.1.into()))
            .padding(12)
            .height(Length::Shrink)
            .style(move |_, _| text_editor::Style { background: Background::Color(bg), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: accent }, placeholder: sec, value: txt, selection: Color { a: 0.35, ..accent } })
            .into()
    } else if task.body.trim().is_empty() {
        button(container(ui::body(l, t!("Clique para escrever uma descrição. Markdown e imagens coladas (Ctrl+V) funcionam.", "Click to write a description. Markdown and pasted images (Ctrl+V) work.")).color(l.text_tertiary())).padding([10, 8]))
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
/// `narrow` = só o ícone, com o rótulo na dica.
fn hold_delete<'a>(t: &'a Tasks, l: &Look, narrow: bool) -> Element<'a, Msg> {
    let frac = t.hold.map_or(0.0, |s| s.elapsed().as_secs_f32() / HOLD.as_secs_f32());
    let c = l.critical();
    // Neutro em repouso (como os "segure para…" da Dev): vermelho só enquanto segura.
    let fg = if t.hold.is_some() { c } else { l.text() };
    let label = (!narrow).then(|| ui::caption(l, t!("Segure para excluir", "Hold to delete")).color(fg).wrapping(text::Wrapping::None));
    let face = Row::new().push(icons::icon(icons::DELETE, ui::ICON_SM, fg)).push(label).spacing(ui::SPACE_XS + ui::SPACE_XXS).align_y(Alignment::Center);
    let inner = Stack::new().push(ui::fill_progress(frac, c)).push(container(face).center(Length::Fill));
    let el = container(inner).width(if narrow { ui::CONTROL_H } else { 150.0 }).height(ui::CONTROL_H).style(ui::control_surface(l, t.hold.is_some()));
    let el = mouse_area(kit::hover_veil(l, el)).on_press(Msg::HoldStart).on_release(Msg::HoldEnd).on_exit(Msg::HoldEnd).interaction(mouse::Interaction::Pointer);
    if narrow { kit::tip(l, el, t!("Segure para excluir", "Hold to delete")) } else { el.into() }
}

/// O painel da tarefa `id`, largura `w`.
pub fn view<'a>(t: &'a Tasks, l: &Look, s: &'a Store, id: u64, w: f32) -> Element<'a, Msg> {
    let (Some((bi, ci, _)), Some(task)) = (s.task_pos(id), s.task(id)) else { return Space::new().into() };
    let b = &s.boards[bi];
    let col = &b.columns[ci];
    // Cabeçalho fixo: onde a tarefa está (abre o menu de status), excluir e fechar.
    let chevron = icons::icon(icons::CHEVRON_DOWN, ui::ICON_SM, l.text_secondary());
    let where_ = button(Row::new().push(status(l, col.tone, col.name.as_str())).push(chevron).spacing(ui::GAP).align_y(Alignment::Center)).padding([ui::SPACE_XS, ui::GAP]).on_press(Msg::StatusMenu).style(kit::row_style(l));
    let close = kit::tip(l, kit::icon_button(l, icons::CLOSE, l.text_secondary(), Some(Msg::Back)), t!("Fechar", "Close"));
    // A chave (F-12): clicar copia, para colar no pedido à IA; por um instante fica "Copiada" (destaque + ✓).
    let copied = t.copied.is_some_and(|(c, at)| c == id && at.elapsed() < crate::COPIED_FOR);
    let face = Row::new().push(ui::caption(l, task.key()).color(if copied { l.accent } else { l.text_secondary() }).wrapping(text::Wrapping::None)).spacing(ui::SPACE_XS).align_y(Alignment::Center);
    let face = if copied { face.push(icons::icon(icons::CHECK, ui::ICON_SM, l.accent)) } else { face };
    let tip = if copied { t!("Copiada", "Copied") } else { t!("Copiar a chave", "Copy key") };
    let key = kit::tip(l, button(face).padding([ui::SPACE_XS, ui::GAP]).on_press(Msg::CopyKey(id)).style(kit::row_style(l)), tip);
    let mut head = Row::new()
        .push(key)
        // Nome de coluna longo corta; excluir e fechar nunca saem da tela.
        .push(container(where_).width(Length::Fill).clip(true));
    // Só concluídas se arquivam (saem do quadro para um `.md` na pasta de arquivadas).
    if col.is_done() {
        head = head.push(kit::tip(l, kit::icon_button(l, icons::PACKAGE, l.text_secondary(), Some(Msg::Archive(vec![id]))), t!("Arquivar", "Archive")));
    }
    // A chave e o Arquivar também pegam largura: o "segure para excluir" vira ícone antes, para o status com ⌄ caber.
    let narrow = HEAD_NARROW + if col.is_done() { ui::CONTROL_H + ui::GAP } else { 0.0 };
    let head = head
        .push(hold_delete(t, l, w < narrow))
        .push(close)
        .spacing(ui::GAP)
        .align_y(Alignment::Center)
        // Mesma altura da barra do topo do quadro: o fio de baixo continua o do quadro.
        .height(crate::board::TOP_H)
        .padding(Padding { top: 0.0, right: PAD_X - ui::ROW_PAD, bottom: 0.0, left: PAD_X - ui::ROW_PAD });
    let title: Element<'a, Msg> = match &t.edit {
        // Mesmo recuo do botão: o título não pula ao editar.
        Some(Edit::Title(v)) => container(input(l, v, crate::untitled(), ui::TITLE, true)).padding([2, 4]).into(),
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
