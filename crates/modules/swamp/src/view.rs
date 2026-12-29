//! A tela da Swamp Land (padrões: `docs/DESIGN.md`, seção Swamp Land; mock: `examples/island.html`).

use crate::chat::{self, Card, Item, Run, Tone, ToolRow};
use crate::island::{Dot, Menu, Msg, SHOWN, SelKey, SleepWhy, Swamp, sprite};
use crate::selectable::{self, Sel};
use crate::mascot::Tool;
use crate::scene::{self, Palette, Scene};
use frog_devland_i18n::{decimal, fmt, t};
use frog_devland_ui::icons::{self, Icon};
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::text::Wrapping;
use iced::widget::{Column, Row, Space, button, canvas, container, markdown, scrollable, text, text_editor};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Pixels, keyboard};

/// Uma fala ocupa no máximo esta fração da ilha (DESIGN).
const BUBBLE_FRAC: f32 = 0.86;
/// Abaixo desta largura o estado do cabeçalho some (o nome e os controles ficam).
const NARROW: f32 = 460.0;
/// O plano aberto rola dentro do cartão acima disto.
const PLAN_MAX: f32 = 320.0;
/// Ilha estreita: se a cena inteira (mais um respiro de lago) não cabe, o pixel cai de 3 para 2 (inteiro, nítido).
const NARROW_PX: f32 = 2.0;
const NARROW_SLACK: f32 = 24.0;
/// Ilha baixa: abaixo desta altura a cena fica compacta (sem as linhas de texto do céu vazio do alto), para o
/// chat não sumir.
const COMPACT_BELOW: f32 = 480.0;
const COMPACT_SKIP: usize = 3;

/// Como a cena cabe na ilha (`size`) com um sprite de `cols` colunas: numa ilha estreita, pixel de 2 (tudo
/// aparece, menor); numa ilha baixa, sem o céu vazio do alto (cena compacta), para o chat não sumir.
fn fit_for(size: iced::Size, cols: usize, scale: f32) -> scene::Fit {
    scene::Fit {
        px: if size.width < scene::sprite_width(cols, scene::PX, scale) + NARROW_SLACK { NARROW_PX } else { scene::PX },
        skip: if size.height < COMPACT_BELOW { COMPACT_SKIP } else { 0 },
    }
}
const MONO: iced::Font = crate::selectable::MONO;

fn bubble<'a>(l: &Look, w: f32, mine: bool, content: Element<'a, Msg>) -> Element<'a, Msg> {
    bubble_in(l, w, mine, false, content)
}

/// Fala selecionável (arrastar, duplo clique, Ctrl+A, Ctrl+C): um editor só de leitura na largura natural da
/// fala (medida uma vez na `Sel`; o editor sozinho ocuparia a largura toda).
fn selectable<'a>(l: &Look, sel: &'a Sel, key: SelKey, color: Color) -> Element<'a, Msg> {
    let selection = Color { a: 0.35, ..l.accent };
    // 2 px de folga: arredondamento da medida não quebra uma linha a mais.
    text_editor(&sel.content)
        .highlight_with::<selectable::Painter>(sel.marks.clone(), selectable::format)
        .on_action(move |a| Msg::Select(key, a))
        .width(sel.natural.ceil() + 2.0)
        .padding(0)
        .size(ui::BODY.0)
        .line_height(text::LineHeight::Absolute(ui::BODY.1.into()))
        .font(ui::FONT)
        .wrapping(Wrapping::WordOrGlyph)
        .style(move |_, _| text_editor::Style { background: Background::Color(Color::TRANSPARENT), border: Border::default(), placeholder: color, value: color, selection })
        .into()
}

/// `queued`: a fala na fila fica a 60% e com contorno terciário (o iced não faz tracejado).
fn bubble_in<'a>(l: &Look, w: f32, mine: bool, queued: bool, content: Element<'a, Msg>) -> Element<'a, Msg> {
    // A fala do usuário: no escuro um degrau de controle; no claro, a superfície elevada com contorno.
    let (bg, stroke) = match (mine, l.dark) {
        (true, true) => (l.control_fill()[1], l.card_stroke()),
        (true, false) => (l.raised(), l.card_stroke_hover()),
        _ => (l.card(), l.card_stroke()),
    };
    let (bg, stroke) = if queued { (Color { a: bg.a * 0.6, ..bg }, l.text_tertiary()) } else { (bg, stroke) };
    let b = container(content).padding([8, 12]).max_width(w * BUBBLE_FRAC).style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke },
        ..Default::default()
    });
    let row = if mine { Row::new().push(Space::new().width(Length::Fill)).push(b) } else { Row::new().push(b).push(Space::new().width(Length::Fill)) };
    row.into()
}

/// Markdown com títulos em semibold (o padrão do iced deixa o título no peso do corpo).
struct Viewer;

impl<'a> markdown::Viewer<'a, Msg> for Viewer {
    fn on_link_click(url: markdown::Uri) -> Msg {
        Msg::Url(url)
    }

    fn heading(&self, settings: markdown::Settings, level: &'a markdown::HeadingLevel, text: &'a markdown::Text, index: usize) -> Element<'a, Msg> {
        let mut s = settings;
        s.style.font = iced::Font { weight: iced::font::Weight::Semibold, ..s.style.font };
        markdown::heading(s, level, text, index, Msg::Url)
    }
}

fn md<'a>(content: &'a markdown::Content, settings: markdown::Settings) -> Element<'a, Msg> {
    markdown::view_with(content.items(), settings, &Viewer)
}

/// No plano, todos os títulos no tamanho do corpo (o título do cartão manda).
fn plan_settings(l: &Look) -> markdown::Settings {
    let mut s = md_settings(l);
    s.h1_size = Pixels(ui::BODY.0);
    s
}

fn md_settings(l: &Look) -> markdown::Settings {
    let mut s = markdown::Settings::with_text_size(Pixels(ui::BODY.0), markdown::Style {
        font: ui::FONT,
        inline_code_padding: Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 4.0 },
        inline_code_highlight: markdown::Highlight { background: Background::Color(l.track()), border: Border { radius: 4.0.into(), ..Border::default() } },
        inline_code_color: l.text(),
        inline_code_font: MONO,
        code_block_font: MONO,
        link_color: l.accent,
    });
    // Só degraus da rampa (DESIGN): título de seção = Subtitle; o resto no tamanho do corpo.
    s.h1_size = Pixels(ui::SUBTITLE.0);
    for h in [&mut s.h2_size, &mut s.h3_size, &mut s.h4_size, &mut s.h5_size, &mut s.h6_size] {
        *h = Pixels(ui::BODY.0);
    }
    s.code_size = Pixels(ui::CAPTION.0);
    s.spacing = Pixels(ui::GAP);
    s
}

fn tool_icon(t: Tool) -> Icon {
    match t {
        Tool::Read => icons::SEARCH,
        Tool::Edit => icons::EDIT,
        Tool::Command => icons::TERMINAL,
        Tool::Web => icons::GLOBE,
    }
}

fn tool_rows<'a>(s: &'a Swamp, l: &Look, rows: &'a [ToolRow]) -> Element<'a, Msg> {
    let mut col = Column::new().spacing(ui::SPACE_XS);
    // A barra só na última linha rodando (várias barras em paralelo não dizem nada a mais).
    let last_running = rows.iter().rposition(|r| r.run == Run::Running);
    for (i, r) in rows.iter().enumerate() {
        let (fg, ic) = match &r.run {
            Run::Running => (l.text(), l.accent),
            Run::Waiting => (l.text(), l.caution()),
            Run::Done => (l.text_secondary(), l.text_tertiary()),
            Run::Failed(_) => (l.critical(), l.critical()),
            Run::NotRun => (l.text_secondary(), l.text_tertiary()),
        };
        let label: Element<'a, Msg> = match r.run {
            // Em andamento no gerúndio; o passado só quando acabou.
            Run::Running | Run::Waiting => ui::caption(l, chat::doing(&r.label)).color(fg).wrapping(Wrapping::WordOrGlyph).into(),
            _ => ui::caption(l, r.label.as_str()).color(fg).wrapping(Wrapping::WordOrGlyph).into(),
        };
        let mut line = Row::new().spacing(ui::GAP).align_y(Alignment::Center);
        if r.sub {
            line = line.push(Space::new().width(ui::LIST_LEAD));
        }
        line = line.push(icons::icon(if r.sub { icons::ROBOT } else { tool_icon(r.tool) }, ui::ICON, ic)).push(label);
        if let Some((add, del)) = r.diff {
            line = line.push(ui::caption(l, format!("+{add}")).color(l.tone(4)));
            if del > 0 {
                line = line.push(ui::caption(l, format!("−{del}")).color(l.tone(8)));
            }
        }
        if r.run == Run::Waiting {
            line = line.push(ui::caption(l, t!("esperando você", "waiting for you")).color(l.text_tertiary()));
        }
        if let Run::Failed(why) = &r.run {
            line = line.push(ui::caption(l, why.as_str()).color(l.critical()));
        }
        col = col.push(line);
        if Some(i) == last_running {
            col = col.push(container(ui::indeterminate(l, s.bar)).height(2).padding(Padding { left: ui::LIST_LEAD + ui::GAP, ..Padding::ZERO }));
        }
    }
    col.into()
}

fn card_box<'a>(l: &Look, danger: bool, content: Column<'a, Msg>) -> Element<'a, Msg> {
    let edge = if danger { l.critical() } else { l.accent };
    let bg = l.card();
    container(content.spacing(ui::GAP)).padding(ui::PAD).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: edge },
        ..Default::default()
    })
    .into()
}

/// Botão do Fluent na altura de controle (28). `None` = desabilitado.
fn btn<'a>(l: &Look, label: &'a str, primary: bool, m: Option<Msg>) -> Element<'a, Msg> {
    let enabled = m.is_some();
    let fg = match (primary, enabled) {
        (_, false) => l.text_tertiary(),
        (true, true) => l.on_accent,
        (false, true) => l.text(),
    };
    let face = container(ui::body(l, label).color(fg).wrapping(Wrapping::None)).center_y(ui::CONTROL_H).padding([0.0, ui::PAD]);
    let b = button(face).padding(0).on_press_maybe(m);
    // O primário desabilitado mantém a forma de primário (a hierarquia não pula para o vizinho).
    if primary {
        return b.style(ui::button_accent(l)).into();
    }
    // Botão padrão do Fluent: fundo de controle e moldura (o sutil, sem moldura, lia como texto).
    let (fills, stroke, hover_stroke, fg) = (l.control_fill(), l.card_stroke(), l.card_stroke_hover(), fg);
    b.style(move |_, st| {
        let (bg, edge) = match st {
            button::Status::Hovered => (fills[1], hover_stroke),
            button::Status::Pressed => (fills[2], stroke),
            button::Status::Disabled => (fills[0], stroke),
            _ => (fills[0], hover_stroke),
        };
        button::Style { background: Some(Background::Color(bg)), text_color: fg, border: Border { radius: ui::RADIUS_CONTROL.into(), width: 1.0, color: edge }, ..Default::default() }
    })
    .into()
}

/// Os botões de um cartão de ferramenta pela ação ("Rodar" / "Não rodar"), pela ferramenta pedida (o
/// título já vem no idioma da tela).
fn verbs(tool: &str) -> (&'static str, &'static str) {
    match tool {
        "Bash" | "PowerShell" => (t!("Rodar", "Run"), t!("Não rodar", "Don't run")),
        "Edit" | "MultiEdit" | "NotebookEdit" => (t!("Editar", "Edit"), t!("Não editar", "Don't edit")),
        "Write" => (t!("Gravar", "Save"), t!("Não gravar", "Don't save")),
        "WebFetch" => (t!("Abrir", "Open"), t!("Não abrir", "Don't open")),
        _ => (t!("Permitir", "Allow"), t!("Não permitir", "Don't allow")),
    }
}

/// Botão com a tecla à direita do rótulo (1, Esc), mais apagada.
fn keyed<'a>(l: &Look, label: &'a str, key: &'a str, primary: bool, m: Msg) -> Element<'a, Msg> {
    let (fg, kc) = if primary { (l.on_accent, Color { a: 0.7, ..l.on_accent }) } else { (l.text(), l.text_tertiary()) };
    let face = container(Row::new().spacing(ui::GAP).align_y(Alignment::Center).push(ui::body(l, label).color(fg).wrapping(Wrapping::None)).push(ui::caption(l, key).color(kc).wrapping(Wrapping::None))).center_y(ui::CONTROL_H).padding([0.0, ui::PAD]);
    let b = button(face).padding(0).on_press(m);
    if primary {
        return b.style(ui::button_accent(l)).into();
    }
    let (fills, stroke, hover_stroke) = (l.control_fill(), l.card_stroke(), l.card_stroke_hover());
    b.style(move |_, st| {
        let (bg, edge) = match st {
            button::Status::Hovered => (fills[1], hover_stroke),
            button::Status::Pressed => (fills[2], stroke),
            _ => (fills[0], hover_stroke),
        };
        button::Style { background: Some(Background::Color(bg)), text_color: fg, border: Border { radius: ui::RADIUS_CONTROL.into(), width: 1.0, color: edge }, ..Default::default() }
    })
    .into()
}

/// Linha de botões que quebra quando a ilha estreita.
fn buttons<'a>(items: impl IntoIterator<Item = Element<'a, Msg>>) -> Element<'a, Msg> {
    Row::with_children(items).spacing(ui::GAP).align_y(Alignment::Center).wrap().vertical_spacing(ui::GAP).into()
}

fn mono_box<'a>(l: &Look, t: &'a str, fg: Color) -> Element<'a, Msg> {
    let bg = l.track();
    container(text(t).font(MONO).size(ui::CAPTION.0).color(fg).wrapping(Wrapping::WordOrGlyph)).padding([4, 8]).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: ui::RADIUS_CONTROL.into(), ..Border::default() },
        ..Default::default()
    })
    .into()
}

/// Radio do Fluent: anel; marcado, cheio de destaque com o miolo claro.
fn radio<'a>(l: &Look, on: bool) -> Element<'a, Msg> {
    let (fill, ring, dot) = if on { (l.accent, l.accent, l.on_accent) } else { (Color::TRANSPARENT, l.text_secondary(), Color::TRANSPARENT) };
    let inner = container(Space::new().width(6).height(6)).style(move |_| container::Style { background: Some(Background::Color(dot)), border: Border { radius: 3.0.into(), ..Border::default() }, ..Default::default() });
    container(inner)
        .center(ui::ICON)
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: (ui::ICON / 2.0).into(), width: 1.0, color: ring }, ..Default::default() })
        .into()
}

fn card<'a>(s: &'a Swamp, l: &Look, c: &'a Card, has_text: bool) -> Element<'a, Msg> {
    match c {
        Card::Tool { ask, title, target, detail, danger, rules } => {
            let id = ask.request_id.clone();
            let mut col = Column::new().push(ui::strong(l, title.as_str())).push(mono_box(l, target, l.text()));
            if !detail.is_empty() {
                col = col.push(mono_box(l, detail, l.text_secondary()));
            }
            if *danger {
                col = col.push(ui::caption(l, chat::danger_reason(target)).color(l.critical()).wrapping(Wrapping::WordOrGlyph));
                let p = frog_devland_ui::hold::progress(s.hold.as_ref(), &id);
                let hold: Element<'a, Msg> = container(frog_devland_ui::hold::wide(l, icons::WARNING, t!("Segure para rodar", "Hold to run"), p, Msg::HoldPress(id.clone()), Msg::HoldEnd)).width(176).into();
                col = col.push(buttons([keyed(l, t!("Não rodar", "Don't run"), "Esc", true, Msg::Deny(id)), hold]));
            } else {
                let (yes, no) = verbs(&ask.tool);
                col = col.push(buttons([keyed(l, yes, "1", true, Msg::Allow { id: id.clone(), always: false }), keyed(l, no, "Esc", false, Msg::Deny(id.clone()))]));
                if !rules.is_empty() {
                    // A regra exata, antes de gravar (DESIGN: o "sempre" diz o que libera).
                    let link = button(Row::new().spacing(ui::GAP).push(ui::caption(l, t!("Sempre permitir neste projeto", "Always allow in this project")).color(l.accent)).push(ui::caption(l, "2").color(l.text_tertiary()))).padding([2, 4]).on_press(Msg::Allow { id, always: true }).style(kit::row_style(l));
                    col = col.push(Column::new().spacing(2).push(kit::tip(l, link, t!("Grava em .claude\\settings.local.json do lar (⋯ › Abrir as permissões)", "Saves to .claude\\settings.local.json in the home folder (⋯ › Open permissions)"))).push(ui::caption(l, fmt(t!("Libera sem perguntar: {}", "Allows without asking: {}"), &[&chat::rules_text(rules)])).color(l.text_tertiary()).wrapping(Wrapping::WordOrGlyph)));
                }
            }
            card_box(l, *danger, col)
        }
        Card::Question { ask } => {
            let id = ask.request_id.clone();
            let qs = ask.input["questions"].as_array().map(Vec::as_slice).unwrap_or_default();
            let mut col = Column::new();
            let mut answered = true;
            for (qi, q) in qs.iter().enumerate() {
                let multi = q["multiSelect"].as_bool().unwrap_or(false);
                let head = Row::new().spacing(ui::GAP).align_y(Alignment::Center).push(ui::strong(l, q["question"].as_str().unwrap_or_default()).wrapping(Wrapping::WordOrGlyph));
                let head = if qs.len() > 1 { head.push(ui::caption(l, fmt(t!("{} de {}", "{} of {}"), &[&(qi + 1), &qs.len()])).color(l.text_tertiary())) } else { head };
                col = col.push(head);
                let chosen = s.picks.get(&(id.clone(), qi));
                answered &= chosen.is_some_and(|c| !c.is_empty());
                for (oi, opt) in q["options"].as_array().map(Vec::as_slice).unwrap_or_default().iter().enumerate() {
                    let label = opt["label"].as_str().unwrap_or_default().to_string();
                    let on = chosen.is_some_and(|c| c.contains(&label));
                    // Uma escolha = radio; várias = caixa de seleção. Centrados na 1ª linha (o rótulo).
                    let mark: Element<'a, Msg> = if multi { icons::icon(if on { icons::CHECKBOX_ON } else { icons::CHECKBOX }, ui::ICON, if on { l.accent } else { l.text_secondary() }).into() } else { radio(l, on) };
                    let mark = container(mark).center_y(ui::BODY.1).center_x(ui::ICON);
                    let key = if qs.len() == 1 && oi < 9 { format!("{}", oi + 1) } else { String::new() };
                    let title = Row::new().spacing(ui::GAP).push(ui::body(l, label.clone()).wrapping(Wrapping::WordOrGlyph)).push(Space::new().width(Length::Fill)).push(ui::caption(l, key).color(l.text_tertiary()));
                    let body = Column::new().push(title).push(ui::caption(l, opt["description"].as_str().unwrap_or_default()).color(l.text_secondary()).wrapping(Wrapping::WordOrGlyph));
                    let face = Row::new().spacing(ui::PAD).align_y(Alignment::Start).push(mark).push(body);
                    col = col.push(button(container(face).padding([6, 8]).width(Length::Fill)).padding(0).width(Length::Fill).on_press(Msg::Pick { id: id.clone(), q: qi, label, multi }).style(kit::row_style(l)));
                }
            }
            let ready = answered || has_text;
            col = col.push(buttons([btn(l, t!("Responder", "Answer"), true, ready.then(|| Msg::Answer(id.clone()))), btn(l, t!("Pular", "Skip"), false, Some(Msg::Deny(id)))]));
            card_box(l, false, col)
        }
        Card::Plan { ask, plan } => {
            let id = ask.request_id.clone();
            let body: Element<'a, Msg> = match s.plan_md(&id) {
                Some(m) => md(m, plan_settings(l)),
                None => ui::body(l, plan.as_str()).into(),
            };
            let more = s.plan_more(&id);
            let bg = l.control_fill()[0];
            let shelf = move |_: &iced::Theme| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CONTROL.into(), ..Border::default() }, ..Default::default() };
            let body: Element<'a, Msg> = if s.plan_open { scrollable(container(body).padding([8, 12]).width(Length::Fill)).height(Length::Shrink).style(kit::scroll_style(l)).into() } else { container(body).padding([8, 12]).width(Length::Fill).into() };
            let mut col = Column::new().push(ui::strong(l, t!("Seguir com este plano?", "Go ahead with this plan?"))).push(container(body).max_height(PLAN_MAX).width(Length::Fill).clip(true).style(shelf));
            if more {
                col = col.push(kit::link(l, if s.plan_open { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, if s.plan_open { t!("Recolher o plano", "Collapse the plan") } else { t!("Ver o plano inteiro", "See the whole plan") }, ui::CONTROL_H, Msg::PlanToggle));
            }
            col = col.push(buttons([
                btn(l, t!("Aprovar e seguir", "Approve and go"), true, Some(Msg::Plan { id: id.clone(), mode: None, approve: true })),
                btn(l, t!("Aprovar com edições automáticas", "Approve with automatic edits"), false, Some(Msg::Plan { id: id.clone(), mode: Some("acceptEdits"), approve: true })),
                btn(l, t!("Pedir ajuste", "Ask for changes"), false, Some(Msg::Plan { id, mode: None, approve: false })),
            ]));
            col = col.push(ui::caption(l, t!("Com edições automáticas, ele edita arquivos sem perguntar até terminar o plano. Comandos continuam pedindo.", "With automatic edits, it edits files without asking until the plan is done. Commands still ask.")).color(l.text_tertiary()).wrapping(Wrapping::WordOrGlyph));
            card_box(l, false, col)
        }
    }
}

fn notice_icon(t: Tone) -> Icon {
    match t {
        Tone::Info | Tone::Past => icons::INFO,
        Tone::Caution => icons::WARNING,
        Tone::Critical => icons::WARNING,
    }
}

/// Aviso no meio da conversa: ícone na cor do tom sobre uma superfície sutil (não parece texto solto).
fn notice<'a>(l: &Look, tone: Tone, icon: Icon, title: &'a str, desc: Element<'a, Msg>, action: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
    let tint = match tone {
        Tone::Info => l.accent,
        Tone::Past => l.text_secondary(),
        Tone::Caution => l.caution(),
        Tone::Critical => l.critical(),
    };
    let bg = l.subtle_fill()[0];
    container(kit::notice_tinted(l, icon, tint, title, desc, action))
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CONTROL.into(), ..Border::default() }, ..Default::default() })
        .into()
}

/// Sugestões do 1º uso (pt-BR, inglês): vão para a caixa (o usuário ainda revisa antes de mandar).
const SUGGESTIONS: [(&str, &str); 3] = [
    ("O que tenho pra fazer hoje na Task Land?", "What do I have to do today in Task Land?"),
    ("Como está o PC agora?", "How is the PC doing right now?"),
    ("Me ajuda a liberar espaço no disco", "Help me free up disk space"),
];

fn chat<'a>(s: &'a Swamp, l: &Look, w: f32, has_text: bool) -> Element<'a, Msg> {
    let mut col = Column::new().spacing(ui::GAP).padding(Padding { top: 4.0, right: ui::LIST_INSET, bottom: 8.0, left: ui::LIST_INSET });
    if s.chat.items.is_empty() && !s.sleeping {
        col = col.push(bubble(l, w, false, ui::body(
                l,
                t!(
                    "Oi! Eu sou o Wooglet.\nMoro aqui no pântano e sou um Claude Code de uso diário: mexo em arquivos, rodo comandos e lembro do que a gente fez. O que vamos fazer hoje?",
                    "Hi! I'm Wooglet.\nI live here in the swamp and I'm an everyday Claude Code: I work with files, run commands and remember what we did. What are we doing today?"
                ),
            ).into()));
        let chips = SUGGESTIONS.iter().map(|&(pt, en)| {
            let t = t!(pt, en);
            btn(l, t, false, Some(Msg::Fill(t.to_string())))
        });
        col = col.push(buttons(chips));
    }
    // Só o fim do dia na tela (o resto está no diário): medir o histórico inteiro a cada delta custa.
    let skip = s.chat.items.len().saturating_sub(SHOWN);
    for (i, item) in s.chat.items.iter().enumerate().skip(skip) {
        let e: Element<'a, Msg> = match item {
            Item::User { text, queued, .. } => {
                let body: Element<'a, Msg> = match s.user_sel(i, text) {
                    Some(sel) => selectable(l, sel, SelKey::User(i), l.text()),
                    None => ui::body(l, text.as_str()).wrapping(Wrapping::WordOrGlyph).into(),
                };
                let mut c = Column::new().push(body);
                if *queued {
                    let when = if s.chat.busy {
                        t!("Na fila: vai depois desta resposta", "Queued: goes after this reply")
                    } else if s.sleeping {
                        t!("Na fila: vai quando ele acordar", "Queued: goes when he wakes up")
                    } else if s.exited {
                        t!("Na fila: vai ao reabrir", "Queued: goes when you reopen")
                    } else {
                        t!("Na fila: vai com a sua próxima mensagem", "Queued: goes with your next message")
                    };
                    c = c.push(Row::new().spacing(ui::GAP).align_y(Alignment::Center).push(ui::caption(l, when).color(l.text_tertiary())).push(button(ui::caption(l, t!("Tirar", "Remove")).color(l.accent)).padding([2, 4]).on_press(Msg::Unqueue(i, text.clone())).style(kit::row_style(l))));
                }
                bubble_in(l, w, true, *queued, c.into())
            }
            Item::Woo { id, text } => {
                let body: Element<'a, Msg> = match s.sel_of(*id) {
                    Some(sel) => selectable(l, sel, SelKey::Woo(*id), l.text()),
                    None => ui::body(l, text.as_str()).wrapping(Wrapping::WordOrGlyph).into(),
                };
                bubble(l, w, false, body)
            }
            Item::Tools(rows) => tool_rows(s, l, rows),
            Item::Card(c) => card(s, l, c, has_text),
            Item::Notice { tone, title, text, undo } => {
                let fg = if *tone == Tone::Critical { l.critical() } else { l.text_secondary() };
                // O "Sempre permitir" tem volta: Desfazer tira a regra.
                let action = (!undo.is_empty()).then(|| btn(l, t!("Desfazer", "Undo"), false, Some(Msg::UndoRules(i))));
                notice(l, *tone, notice_icon(*tone), title.as_str(), ui::caption(l, text.as_str()).color(fg).wrapping(Wrapping::WordOrGlyph).into(), action)
            }
        };
        col = col.push(e);
    }
    // O estado (problema, versão, dormindo) fica no fim: o chat é ancorado embaixo, e lá em cima ninguém veria.
    if let Some((title, detail)) = &s.problem {
        // Erro com a saída: tentar de novo, ou mudar o modo.
        let action = match title.as_str() {
            crate::island::BYPASS_PROBLEM => Some(btn(l, t!("Mudar o modo", "Change mode"), false, Some(Msg::Open(Menu::Mode)))),
            _ => Some(btn(l, t!("Tentar de novo", "Try again"), false, Some(Msg::Retry))),
        };
        col = col.push(notice(l, Tone::Critical, icons::WARNING, crate::island::problem_title(title), ui::caption(l, detail.as_str()).color(l.critical()).wrapping(Wrapping::WordOrGlyph).into(), action));
    }
    if s.outdated {
        let v = s.version.clone().unwrap_or_default();
        col = col.push(notice(l, Tone::Caution, icons::WARNING, t!("Atualize o Claude Code", "Update Claude Code"), ui::caption(l, fmt(t!("Esta versão ({}) é mais antiga que a testada. Rode claude update num terminal.", "This version ({}) is older than the tested one. Run claude update in a terminal."), &[&v])).color(l.text_secondary()).into(), None));
    }
    if s.sleeping {
        // O motivo e se o diário terminou de verdade (nada de "guardou" quando não deu tempo).
        let why = match s.slept {
            Some((SleepWhy::Asked, true)) => t!(
                "Foi dormir quando você pediu e guardou no diário o que importava. Escreva qualquer coisa para acordar ele.",
                "Went to sleep when you asked and saved what mattered in the diary. Type anything to wake him up."
            ),
            Some((SleepWhy::Asked, false)) => t!("Foi dormir quando você pediu. Escreva qualquer coisa para acordar ele.", "Went to sleep when you asked. Type anything to wake him up."),
            Some((SleepWhy::Stuck, _)) => t!(
                "Foi dormir sem terminar o diário. Depois de acordar, use ⋯ › Guardar no diário agora se quiser guardar algo.",
                "Went to sleep without finishing the diary. Once he's awake, use ⋯ › Save to diary now if you want to keep something."
            ),
            Some((SleepWhy::Waiting, _)) => t!(
                "Ficou 20 min esperando a sua resposta e cancelou o que ia fazer. Se ainda quiser, peça de novo.",
                "Waited 20 min for your answer and canceled what he was about to do. Ask again if you still want it."
            ),
            Some((SleepWhy::Idle, true)) => t!(
                "Ficou 20 min sem conversa e guardou no diário o que importava. Escreva qualquer coisa para acordar ele.",
                "Had no conversation for 20 min and saved what mattered in the diary. Type anything to wake him up."
            ),
            _ => t!("Ficou um tempo sem conversa e foi descansar. Escreva qualquer coisa para acordar ele.", "Had no conversation for a while and went to rest. Type anything to wake him up."),
        };
        col = col.push(notice(l, Tone::Info, icons::MOON, t!("O Wooglet foi dormir", "Wooglet went to sleep"), ui::caption(l, why).color(l.text_secondary()).into(), Some(btn(l, t!("Acordar", "Wake up"), false, Some(Msg::Wake)))));
    }
    if s.exited {
        col = col.push(notice(
            l,
            Tone::Critical,
            icons::WARNING,
            t!("O Wooglet parou de responder", "Wooglet stopped responding"),
            ui::caption(l, t!("O processo do Claude Code fechou sozinho. Reabrir continua esta conversa de onde parou.", "The Claude Code process closed on its own. Reopening continues this conversation where it left off.")).color(l.critical()).into(),
            Some(btn(l, t!("Reabrir", "Reopen"), false, Some(Msg::Reopen))),
        ));
    }
    col.into()
}

/// Altura do esmaecido nas bordas do chat.
const FADE_H: f32 = ui::PAD + ui::GAP;

/// O chat colado no sapo: um vão que cresce em cima e a rolagem (do tamanho do conteúdo, até o espaço
/// todo) ancorada embaixo. Com conversa escondida, a borda esmaece em vez de cortar seco (`edges`: em cima,
/// sob o cabeçalho; embaixo, onde o chat encontra o sapo), sem mensagem nenhuma.
fn chat_area<'a>(s: &'a Swamp, l: &Look, w: f32, has_text: bool) -> Element<'a, Msg> {
    let scroll = scrollable(chat(s, l, w, has_text))
        .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(ui::SPACE_XS).scroller_width(ui::SPACE_XS).margin(ui::SPACE_XXS)))
        .anchor_bottom()
        .height(Length::Shrink)
        .width(Length::Fill)
        .style(kit::scroll_style(l));
    Column::new().push(Space::new().height(Length::Fill)).push(crate::edges::Edges::new(scroll, l.window_bg(), l.card_stroke(), FADE_H, ui::SPACE_XS + 2.0 * ui::SPACE_XXS)).height(Length::Fill).into()
}

fn todos<'a>(s: &'a Swamp, l: &Look) -> Option<Element<'a, Msg>> {
    if s.chat.todos.is_empty() || s.chat.todos.iter().all(|t| t.status == "completed") {
        return None;
    }
    let done = s.chat.todos.iter().filter(|t| t.status == "completed").count();
    let now = s.chat.todos.iter().find(|t| t.status == "in_progress").map(|t| t.text.as_str()).unwrap_or_default();
    let head = Row::new()
        .spacing(ui::GAP)
        .align_y(Alignment::Center)
        .push(icons::icon(icons::LIST, ui::ICON, l.text_secondary()))
        .push(ui::caption(l, fmt(t!("Tarefas {} de {}", "Tasks {} of {}"), &[&done, &s.chat.todos.len()])).color(l.text()).wrapping(Wrapping::None))
        .push(container(ui::caption(l, now).color(l.text_secondary()).wrapping(Wrapping::None)).width(Length::Fill).clip(true))
        .push(icons::icon(if s.todos_open { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, ui::ICON_SM, l.text_secondary()));
    let mut col = Column::new().push(button(container(head).padding([4, 8]).width(Length::Fill)).padding(0).width(Length::Fill).on_press(Msg::TodosToggle).style(kit::row_style(l)));
    if s.todos_open {
        for t in &s.chat.todos {
            let (ic, fg) = match t.status.as_str() {
                "completed" => (icons::CHECKBOX_ON, l.text_tertiary()),
                "in_progress" => (icons::CHECKBOX, l.accent),
                _ => (icons::CHECKBOX, l.text_secondary()),
            };
            col = col.push(Row::new().spacing(ui::GAP).padding([2, 8]).align_y(Alignment::Center).push(icons::icon(ic, ui::ICON_SM, fg)).push(ui::caption(l, t.text.as_str()).color(if t.status == "completed" { l.text_tertiary() } else { l.text() }).wrapping(Wrapping::WordOrGlyph)));
        }
    }
    let (bg, stroke) = (l.subtle_fill()[0], l.card_stroke());
    let bar = container(col).width(Length::Fill).clip(true).style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CONTROL.into(), width: 1.0, color: stroke }, ..Default::default() });
    Some(container(bar).padding(Padding { top: 0.0, right: ui::LIST_INSET, bottom: 4.0, left: ui::LIST_INSET }).into())
}

/// Atalhos da caixa conforme o que está pendente (o rodapé diz o mesmo).
#[derive(Clone)]
struct Keys {
    /// Pergunta única pendente com a caixa vazia: 1–9 escolhem (id, rótulos, multisseleção).
    pick: Option<(String, Vec<String>, bool)>,
    /// Shift+Tab: o próximo modo (índice do menu de modos).
    next_mode: u32,
    /// Cartão de ferramenta sem perigo, caixa vazia: 1 aprova, 2 "sempre" (id, há regra).
    approve: Option<(String, bool)>,
    /// Lista do `/` aberta: os comandos e a linha marcada (setas, Tab, Enter).
    slash: Option<(Vec<String>, usize)>,
}

fn keys(s: &Swamp, empty: bool, m: &[&(String, String)]) -> Keys {
    let pick = match s.chat.pending() {
        Some(Card::Question { ask }) if empty => {
            let qs = ask.input["questions"].as_array().map(Vec::as_slice).unwrap_or_default();
            match qs {
                [q] => Some((ask.request_id.clone(), q["options"].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(|o| o["label"].as_str().unwrap_or_default().to_string()).collect(), q["multiSelect"].as_bool().unwrap_or(false))),
                _ => None,
            }
        }
        _ => None,
    };
    let next_mode = match s.chat.mode.as_str() {
        "acceptEdits" => 3,
        "plan" => 4,
        "auto" => 1,
        _ => 2,
    };
    let approve = match s.chat.pending() {
        Some(Card::Tool { ask, danger: false, rules, .. }) if empty => Some((ask.request_id.clone(), !rules.is_empty())),
        _ => None,
    };
    let slash = (!m.is_empty()).then(|| (m.iter().map(|(n, _)| n.clone()).collect(), s.slash_sel.min(m.len() - 1)));
    Keys { pick, next_mode, approve, slash }
}

fn hint(s: &Swamp, k: &Keys, narrow: bool) -> String {
    let text = match s.chat.pending() {
        _ if k.slash.is_some() => return (if narrow { "↑↓ · Tab · Enter" } else { t!("↑↓ escolhe · Tab completa · Enter usa · Esc apaga", "↑↓ choose · Tab complete · Enter use · Esc clear") }).to_string(),
        Some(Card::Question { .. }) => match &k.pick {
            Some((_, labels, _)) if labels.len() > 1 => return fmt(t!("1–{} escolhe · Enter responde · Esc pula", "1–{} choose · Enter answer · Esc skip"), &[&labels.len().min(9)]),
            _ => t!("Enter responde · Esc pula", "Enter answer · Esc skip"),
        },
        Some(Card::Plan { .. }) => t!("Enter pede ajuste com o seu texto · Esc recusa", "Enter ask for changes with your text · Esc decline"),
        Some(Card::Tool { danger: true, .. }) => t!("Segure o botão para rodar · Esc recusa", "Hold the button to run · Esc decline"),
        Some(Card::Tool { ask, rules, .. }) if k.approve.is_some() => {
            let (yes, no) = verbs(&ask.tool);
            let (yes, no) = (yes.to_lowercase(), no.to_lowercase());
            return if rules.is_empty() { format!("1 {yes} · Esc {no}") } else { fmt(t!("1 {} · 2 sempre · Esc {}", "1 {} · 2 always · Esc {}"), &[&yes, &no]) };
        }
        Some(Card::Tool { .. }) => t!("Enter recusa e manda o seu texto · Esc recusa", "Enter decline and send your text · Esc decline"),
        None if s.chat.busy => t!("Esc interrompe · Enter põe na fila", "Esc stop · Enter queue"),
        None if narrow => t!("/ comandos · Shift+Tab muda o modo", "/ commands · Shift+Tab change mode"),
        None => t!("/ comandos · Shift+Tab muda o modo · Shift+Enter quebra linha", "/ commands · Shift+Tab change mode · Shift+Enter new line"),
    };
    text.to_string()
}

fn composer<'a>(s: &'a Swamp, l: &Look, typed: &str, w: f32, matches: &[&(String, String)]) -> Element<'a, Msg> {
    let busy = s.chat.busy;
    let has = !typed.trim().is_empty();
    let (txt, ph, accent) = (l.text(), l.text_tertiary(), l.accent);
    let placeholder = if s.sleeping {
        t!("Escreva para acordar o Wooglet…", "Type to wake Wooglet…")
    } else if s.exited {
        t!("Escreva para reabrir e continuar…", "Type to reopen and continue…")
    } else {
        match s.chat.pending() {
            Some(Card::Tool { .. }) => t!("Ou diga o que fazer em vez disso…", "Or say what to do instead…"),
            Some(Card::Question { .. }) => t!("Ou responda com as suas palavras…", "Or answer in your own words…"),
            Some(Card::Plan { .. }) => t!("O que mudar no plano?", "What should change in the plan?"),
            None => t!("Fala com o Wooglet…", "Talk to Wooglet…"),
        }
    };
    let k = keys(s, !has, matches);
    // O rodapé sai antes: a closura das teclas fica com o `k` (sem cópia).
    let hint_text = hint(s, &k, w < NARROW);
    let kb = k;
    let editor = text_editor(&s.composer)
        .placeholder(placeholder)
        .on_action(Msg::Edit)
        .font(ui::FONT)
        .size(ui::BODY.0)
        .line_height(text::LineHeight::Absolute(ui::BODY.1.into()))
        .padding([6, 4])
        .height(Length::Shrink)
        .max_height(4.0 * ui::BODY.1 + 12.0)
        .key_binding(move |kp| {
            if !matches!(kp.status, text_editor::Status::Focused { .. }) {
                return None;
            }
            match &kp.key {
                keyboard::Key::Named(keyboard::key::Named::Enter) if !kp.modifiers.shift() => Some(text_editor::Binding::Custom(match &kb.slash {
                    Some((names, sel)) => Msg::SlashGo(names[*sel].clone()),
                    None => Msg::Send,
                })),
                keyboard::Key::Named(keyboard::key::Named::ArrowUp) if kb.slash.is_some() => Some(text_editor::Binding::Custom(Msg::SlashMove(-1))),
                keyboard::Key::Named(keyboard::key::Named::ArrowDown) if kb.slash.is_some() => Some(text_editor::Binding::Custom(Msg::SlashMove(1))),
                keyboard::Key::Named(keyboard::key::Named::Tab) if !kp.modifiers.shift() && kb.slash.is_some() => kb.slash.as_ref().map(|(names, sel)| text_editor::Binding::Custom(Msg::Slash(names[*sel].clone()))),
                keyboard::Key::Named(keyboard::key::Named::Escape) => Some(text_editor::Binding::Custom(Msg::Escape)),
                keyboard::Key::Named(keyboard::key::Named::Tab) if kp.modifiers.shift() => Some(text_editor::Binding::Custom(Msg::Picked(Menu::Mode, Some(kb.next_mode)))),
                keyboard::Key::Character(c) if kp.modifiers.is_empty() => {
                    let digit = c.parse::<usize>().ok().filter(|d| (1..=9).contains(d));
                    match (&kb.pick, &kb.approve, digit) {
                        (Some((id, labels, multi)), _, Some(d)) if d <= labels.len() => Some(text_editor::Binding::Custom(Msg::Pick { id: id.clone(), q: 0, label: labels[d - 1].clone(), multi: *multi })),
                        (_, Some((id, _)), Some(1)) => Some(text_editor::Binding::Custom(Msg::Allow { id: id.clone(), always: false })),
                        (_, Some((id, true)), Some(2)) => Some(text_editor::Binding::Custom(Msg::Allow { id: id.clone(), always: true })),
                        _ => text_editor::Binding::from_key_press(kp),
                    }
                }
                _ => text_editor::Binding::from_key_press(kp),
            }
        })
        .style(move |_, _| text_editor::Style { background: Background::Color(Color::TRANSPARENT), border: Border::default(), placeholder: ph, value: txt, selection: Color { a: 0.35, ..accent } });
    // Com um cartão esperando, o texto vai no lugar dele (Enter): o botão é "mandar", não "parar".
    let send: Element<'a, Msg> = if busy && s.chat.pending().is_none() {
        // Parar = quadrado cheio (o glifo do Windows é vazado e parece caixa de seleção; DESIGN).
        let fg = l.text();
        let square = container(Space::new().width(10).height(10)).style(move |_| container::Style { background: Some(Background::Color(fg)), border: Border { radius: 2.0.into(), ..Border::default() }, ..Default::default() });
        kit::tip(l, button(container(square).center(ui::CONTROL_H)).padding(0).on_press(Msg::Stop).style(kit::row_style(l)), t!("Interromper (Esc)", "Stop (Esc)"))
    } else {
        let tip = if s.chat.pending().is_some() { t!("Mandar no lugar (Enter)", "Send instead (Enter)") } else { t!("Enviar (Enter)", "Send (Enter)") };
        kit::tip(l, kit::icon_button(l, icons::SEND, if has { l.accent } else { l.text_tertiary() }, has.then_some(Msg::Send)), tip)
    };
    let line = Row::new().spacing(ui::SPACE_XS).align_y(Alignment::End).push(container(editor).width(Length::Fill)).push(send).padding(Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 8.0 });
    // Caixa de texto do Fluent: contorno sutil e a linha de baixo (1 px; 2 px de destaque com foco).
    let (bg, stroke) = (l.control_fill()[0], l.card_stroke_hover());
    let (bar_h, bar_c) = if s.focused { (2.0, l.accent) } else { (1.0, l.text_tertiary()) };
    let bar = container(Space::new().height(bar_h)).width(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(bar_c)), ..Default::default() });
    let field = container(Column::new().push(line).push(Space::new().height(2.0 - bar_h)).push(bar)).width(Length::Fill).clip(true).style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: ui::RADIUS_CONTROL.into(), width: 1.0, color: stroke },
        ..Default::default()
    });
    let cost = if s.chat.cost_usd > 0.0 { format!("US$ {}", decimal(s.chat.cost_usd, 2)) } else { String::new() };
    let foot = Row::new().spacing(ui::GAP).push(container(ui::caption(l, hint_text).color(l.text_tertiary()).wrapping(Wrapping::None)).width(Length::Fill).clip(true)).push(ui::caption(l, cost).color(l.text_tertiary()));
    Column::new().spacing(ui::SPACE_XS).push(field).push(foot).padding(Padding { top: 4.0, right: ui::LIST_INSET, bottom: ui::PAD, left: ui::LIST_INSET }).into()
}

/// Largura da coluna do nome do comando na lista do `/`.
const SLASH_NAME_W: f32 = 120.0;

/// A lista do `/`: flutua sobre a caixa (não empurra o sapo); a linha marcada segue as setas.
fn slash_popup<'a>(s: &'a Swamp, l: &Look, m: &[&'a (String, String)]) -> Option<Element<'a, Msg>> {
    if m.is_empty() {
        return None;
    }
    let sel = s.slash_sel.min(m.len() - 1);
    let mut pop = Column::new().spacing(0);
    for (i, (name, desc)) in m.iter().enumerate() {
        let face = Row::new().spacing(ui::PAD).align_y(Alignment::Center).push(container(text(name.as_str()).font(MONO).size(ui::CAPTION.0).color(l.text()).wrapping(Wrapping::None)).width(SLASH_NAME_W).clip(true)).push(ui::caption(l, desc.as_str()).color(l.text_secondary()).wrapping(Wrapping::None));
        let mark = if i == sel { l.subtle_fill()[1] } else { Color::TRANSPARENT };
        let row = container(face).padding([0.0, ui::GAP]).center_y(ui::ROW_H_1).width(Length::Fill).clip(true).style(move |_| container::Style { background: Some(Background::Color(mark)), border: Border { radius: ui::RADIUS_CONTROL.into(), ..Border::default() }, ..Default::default() });
        pop = pop.push(button(row).padding(0).width(Length::Fill).on_press(Msg::Slash(name.clone())).style(kit::row_style(l)));
    }
    // Flyout do Fluent: superfície de flyout, contorno e a sombra levantada (sem sombra no renderizador de CPU).
    let (bg, stroke, shadow) = (l.flyout(), l.card_stroke(), l.shadow(true));
    Some(container(pop).padding(ui::SPACE_XS).width(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke }, shadow, ..Default::default() }).into())
}

/// "claude-opus-5-5" → "Opus 5.5" (antes de o `initialize` trazer o nome bonito).
fn pretty_model(id: &str) -> String {
    let parts: Vec<&str> = id.trim_start_matches("claude-").split('-').collect();
    match parts.as_slice() {
        [] | [""] => t!("Modelo padrão", "Default model").into(),
        [name, rest @ ..] => {
            let mut n = name.to_string();
            if let Some(c) = n.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            let ver: Vec<&str> = rest.iter().copied().take_while(|p| p.chars().all(|c| c.is_ascii_digit()) && p.len() <= 2).collect();
            if ver.is_empty() { n } else { format!("{n} {}", ver.join(".")) }
        }
    }
}

fn header<'a>(s: &'a Swamp, l: &Look, w: f32) -> Element<'a, Msg> {
    let (dot, label) = s.status();
    let color = match dot {
        Dot::Ok => l.accent,
        Dot::Wait => l.caution(),
        Dot::Error => l.critical(),
        Dot::Off => l.text_tertiary(),
    };
    let model = s.models.iter().find(|(v, _)| v != "default" && s.chat.model.contains(v.as_str())).map(|(_, n)| n.clone()).unwrap_or_else(|| pretty_model(&s.chat.model));
    let mode = crate::island::mode_label(&s.chat.mode);
    let pill = |label: String, ic: Option<Icon>, m: Msg, plan: bool| {
        let mut r = Row::new().spacing(ui::SPACE_XS).align_y(Alignment::Center);
        if let Some(i) = ic {
            r = r.push(icons::icon(i, ui::ICON_SM, l.text_secondary()));
        }
        r = r.push(ui::caption(l, label).color(if plan { l.accent } else { l.text() }).wrapping(Wrapping::None)).push(icons::icon(icons::CHEVRON_DOWN, ui::ICON_SM, l.text_secondary()));
        button(container(r).center_y(ui::CONTROL_H).padding([0.0, ui::GAP])).padding(0).on_press(m).style(kit::row_style(l))
    };
    let mut row = Row::new().spacing(ui::GAP).align_y(Alignment::Center).push(ui::dot(color, ui::DOT)).push(ui::strong(l, "Wooglet").wrapping(Wrapping::None));
    // Estreita: o estado some (a bolinha continua dizendo a cor); larga: cortado, nunca empurra os controles.
    row = row.push(if w >= NARROW { Element::from(container(ui::caption(l, label).color(l.text_tertiary()).wrapping(Wrapping::None)).width(Length::Fill).clip(true)) } else { Space::new().width(Length::Fill).into() });
    let row = row
        .push(kit::tip(l, pill(model, None, Msg::Open(Menu::Model), false), t!("Modelo", "Model")))
        .push(kit::tip(l, pill(mode.to_string(), (s.chat.mode == "auto").then_some(icons::BOLT), Msg::Open(Menu::Mode), s.chat.mode == "plan"), t!("Modo de permissão (Shift+Tab)", "Permission mode (Shift+Tab)")))
        .push(kit::tip(l, kit::icon_button(l, icons::MORE, l.text_secondary(), Some(Msg::Open(Menu::More))), t!("Mais", "More")));
    container(row).padding(Padding { top: ui::PANEL_INSET, right: 8.0, bottom: 0.0, left: ui::PAD }).center_y(ui::HEADER_H + ui::PANEL_INSET).into()
}

/// A ilha inteira; a largura decide o estado do cabeçalho e a largura das falas.
pub fn view<'a>(s: &'a Swamp, l: &Look) -> Element<'a, Msg> {
    let l = *l;
    iced::widget::responsive(move |size| {
        let w = size.width;
        let typed = s.composer.text();
        let matches = s.slash_matches_for(&typed);
        let has_text = !typed.trim().is_empty();
        let (anim, frame) = s.mascot.frame();
        let sp = sprite();
        let fr = sp.anim(anim).and_then(|a| a.frames.get(frame)).or_else(|| sp.anim("eye-open").and_then(|a| a.frames.first()));
        let cols = fr.and_then(|f| f.rows.first()).map_or(0, Vec::len);
        let fit = fit_for(size, cols, s.scale);
        let scene: Element<'a, Msg> = match fr {
            Some(f) => {
                // O sapo é clicável (carinho): a folha acordado, o símbolo na água dormindo.
                // Em pixel da cena (R8), com folga: o fantoche e as mãos (até a mão levantada) em x 5..40 e y 6..30;
                // o símbolo na água em x 31..44 e y 16..24. Fora disso (o céu vazio) não é clicável.
                let (x0, x1, y0, y1) = if s.sleeping { (31.0, 44.0, 16.0, 24.0) } else { (5.0, 40.0, 6.0, 30.0) };
                let y0 = (y0 - 2.0 * fit.skip as f32).max(0.0);
                let y1 = y1 - 2.0 * fit.skip as f32;
                // Mesmo arredondamento do desenho (a 125%, a linha tem 6,4 DIP, não 6): o clique cai em cima do sapo.
                let cw = scene::cell_w(fit.px, s.scale);
                let ph = scene::row_h(fit.px, s.scale) / 2.0;
                let left = scene::sprite_width(0, fit.px, s.scale);
                let hit = iced::widget::mouse_area(Space::new().width((x1 - x0) * cw).height((y1 - y0) * ph)).on_press(Msg::Pet).interaction(iced::mouse::Interaction::Pointer);
                let over = Column::new().push(Space::new().height(scene::top(s.scale) + y0 * ph)).push(Row::new().push(Space::new().width(left + x0 * cw)).push(hit));
                // Dois canvas: o sapo (refeito a cada quadro) e o lago até a borda (só com tema, escala e tamanho).
                let pal = Palette::new(s.dark, l.accent);
                let h = fit.height(s.scale);
                let frog = canvas(Scene { frame: f, palette: pal, cache: &s.scene, scale: s.scale, fit, hearts: &s.hearts, dark: s.dark }).width(scene::sprite_width(cols, fit.px, s.scale)).height(h);
                let pond = canvas(scene::Pond { cache: &s.pond, water: pal.water, glint: pal.glint, scale: s.scale, fit, from: cols }).width(Length::Fill).height(h);
                iced::widget::stack![Row::new().push(frog).push(pond), over].into()
            }
            None => Space::new().height(fit.height(s.scale)).into(),
        };
        let mut col = Column::new().push(header(s, &l, w)).push(chat_area(s, &l, w, has_text));
        // Sempre na mesma posição (vazia = 0 px): se a caixa mudasse de lugar na coluna, o iced a recriaria e o
        // foco iria embora no meio da digitação.
        col = col.push(todos(s, &l).unwrap_or_else(|| Space::new().height(0).into()));
        let main: Element<'a, Msg> = col.push(scene).push(composer(s, &l, &typed, w, &matches)).height(Length::Fill).into();
        // A pilha existe sempre (só a camada de cima muda): trocar a estrutura recriaria a caixa de texto e
        // tiraria o foco ao digitar "/".
        let mut over = Column::new().push(Space::new().height(Length::Fill));
        if let Some(pop) = slash_popup(s, &l, &matches) {
            // Ancorada logo acima da caixa: altura da caixa (1 a 4 linhas) + rodapé + margens.
            let lines = s.composer.line_count().clamp(1, 4) as f32;
            let below = lines * ui::BODY.1 + 12.0 + 2.0 + ui::SPACE_XS * 3.0 + ui::CAPTION.1 + ui::PAD;
            over = over.push(container(pop).padding(Padding { top: 0.0, right: ui::LIST_INSET, bottom: ui::SPACE_XS, left: ui::LIST_INSET })).push(Space::new().height(below));
        }
        iced::widget::stack![main, over].into()
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::{COMPACT_BELOW, COMPACT_SKIP, NARROW_PX, fit_for, pretty_model};
    use crate::scene::{self, Fit};
    use iced::Size;

    #[test]
    fn a_cena_cabe_na_ilha() {
        let full = scene::sprite_width(44, scene::PX, 1.0);
        assert_eq!(fit_for(Size::new(800.0, 700.0), 44, 1.0), Fit { px: scene::PX, skip: 0 }, "ilha grande: a cena inteira");
        assert_eq!(fit_for(Size::new(full, 700.0), 44, 1.0).px, NARROW_PX, "estreita: pixel menor em vez de cortar");
        assert_eq!(fit_for(Size::new(800.0, COMPACT_BELOW - 1.0), 44, 1.0).skip, COMPACT_SKIP, "baixa: sem o céu do alto");
        assert_eq!(fit_for(Size::new(800.0, COMPACT_BELOW), 44, 1.0).skip, 0);
        let compact = Fit { px: scene::PX, skip: COMPACT_SKIP };
        assert!(compact.height(1.0) < Fit { px: scene::PX, skip: 0 }.height(1.0), "a compacta é mais baixa");
        // A 125% a altura acompanha as linhas arredondadas do desenho (8 px físicos por linha de 2 pixels).
        let full = Fit { px: 3.0, skip: 0 };
        assert_eq!(full.height(1.0), 98.0);
        assert!((full.height(1.25) - (4.0 + 15.0 * 6.4 + 4.0)).abs() < 1e-3, "a última fileira cabe no canvas");
    }

    #[test]
    fn nome_do_modelo() {
        assert_eq!(pretty_model("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(pretty_model("claude-sonnet-5-5-20261201"), "Sonnet 5.5");
        assert_eq!(pretty_model(""), "Modelo padrão");
    }
}
