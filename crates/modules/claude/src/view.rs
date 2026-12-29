//! Tela da Agent Land no padrão da Dev (`docs/DESIGN.md`): cartão "Limites" fixo no topo (linhas de métrica
//! como a de Memória da aba Sistema) e, embaixo, o cartão Sessões esticado até o fim da ilha (só ele rola).
use crate::data::SessionRow;
use crate::settings::Line;
use crate::{Claude, Msg, Place, Toggle};
use claude_status::Window;
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::icons;
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::text::Wrapping;
use iced::widget::{Column, Row, Space, container, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length};

/// Colunas da linha de métrica (as mesmas da aba Sistema da Dev): rótulo e valor alinhado à direita.
const LABEL_W: f32 = ui::METRIC_LABEL_W;
const VALUE_W: f32 = ui::METRIC_VALUE_W;
/// Recuo do conteúdo sem caixa à esquerda (alinha com o título do cartão).
const INDENT: f32 = ui::LIST_LEAD + ui::PAD;
/// Altura de uma linha de legenda (`CAPTION`).
const CAPTION_H: f32 = ui::CAPTION.1;
/// Largura dos botões de ligar e da confirmação (ícone + "Turn on" cabem sem cortar).
const CONFIRM_W: f32 = kit::BUTTON_MID_W;

fn one_line<'a>(t: iced::widget::Text<'a>) -> Element<'a, Msg> {
    container(t.wrapping(Wrapping::None)).width(Length::Fill).clip(true).into()
}

fn lead<'a>(e: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    container(e).center(ui::LIST_LEAD).into()
}

fn indented<'a>(e: impl Into<Element<'a, Msg>>, h: f32) -> Element<'a, Msg> {
    kit::line(Row::new().push(Space::new().width(INDENT)).push(e), h)
}

/// Último cartão: cabeçalho fixo e linhas rolando até o fim da ilha (respiro embaixo: a última linha
/// não corta rente ao canto).
fn fill_panel<'a>(l: &Look, header: Element<'a, Msg>, body: Vec<Element<'a, Msg>>) -> Element<'a, Msg> {
    let rows = Column::with_children(body).push(Space::new().height(ui::SPACE_XS)).width(Length::Fill);
    let pad = iced::Padding { top: ui::PANEL_INSET, right: ui::PANEL_INSET, bottom: ui::PANEL_INSET + ui::SPACE_XS, left: ui::PANEL_INSET };
    ui::card(l, Column::new().push(header).push(kit::scroll(l, rows)).height(Length::Fill)).padding(pad).height(Length::Fill).into()
}

/// Erro de uma ação, no cartão de onde ela saiu: título pela origem e o detalhe em `critical`.
fn error_row<'a>(c: &'a Claude, l: &Look, place: Place) -> Option<Element<'a, Msg>> {
    let e = c.error.as_ref().filter(|e| e.place == place)?;
    Some(kit::notice(l, icons::WARNING, e.title, ui::caption(l, e.detail.as_str()).color(l.critical()).into(), None))
}

/// A ilha: cartão Limites no topo e Sessões até o fim.
pub fn view<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    Column::new().push(limits_panel(c, l)).push(sessions_panel(c, l)).spacing(ui::GAP).height(Length::Fill).into()
}

fn limits_panel<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    let now = c.now();
    // Parte do Claude só com o Claude Code nesta máquina (o `claude.exe` ou o do WSL já visto).
    let claude = c.has_claude || c.wsl.is_some();
    let codex = c.usage.as_ref().and_then(|u| u.codex);
    let ours = claude && matches!(c.line, Some(Ok(Line::Ours)));
    let model = c.status.as_ref().map(|s| s.model.as_str()).filter(|m| !m.is_empty() && claude);
    let meta = match (c.plan.as_deref().filter(|_| claude), model) {
        (Some(p), Some(m)) => Some(format!("{p} · {m}")),
        (Some(p), None) => Some(p.to_owned()),
        (None, Some(m)) => Some(m.to_owned()),
        (None, None) => None,
    };
    let mut trailing = Row::new().spacing(ui::GAP).align_y(Alignment::Center);
    if ours && let Some(s) = &c.status {
        trailing = trailing.push(ui::caption(l, fmt(t!("dados de {}", "as of {}"), &[&c.when(s.at, now)])).color(l.text_tertiary()).wrapping(Wrapping::None));
    }
    if ours {
        trailing = trailing.push(kit::tip(l, kit::icon_button(l, icons::MORE, l.text_secondary(), c.toggling.is_none().then_some(Msg::Menu)), t!("Mais opções", "More options")));
    }
    // Meta numa linha só, cortada antes das ações (ilha estreita).
    let meta: Option<Element<'a, Msg>> = meta.map(|m| container(ui::caption(l, m).wrapping(Wrapping::None)).width(Length::Fill).clip(true).into());
    let head = kit::header(l, icons::GAUGE, t!("Limites", "Limits"), meta, Some(trailing.into()));
    let mut body: Vec<Element<'a, Msg>> = Vec::new();
    body.extend(error_row(c, l, Place::Limits));
    if claude && codex.is_some() {
        body.push(kit::subheader(l, "Claude Code"));
    }
    match &c.line {
        // Esqueleto na altura do corpo pronto (duas janelas): nada pula ao carregar.
        _ if !c.ready => body.extend(kit::skeleton_rows(l, c.phase(), 2, ui::METRIC_H + CAPTION_H)),
        // Sem o Claude Code: só o Codex; sem nenhum dos dois, o esqueleto até a 1ª leitura e depois o vazio.
        _ if !claude => {
            if c.usage.is_none() {
                body.extend(kit::skeleton_rows(l, c.phase(), 2, ui::METRIC_H + CAPTION_H));
            } else if codex.is_none() {
                body.push(kit::notice(
                    l,
                    icons::INFO,
                    t!("Sem limites para mostrar", "No limits to show"),
                    ui::caption(l, t!("Só o Claude Code e o Codex informam limites.", "Only Claude Code and Codex report limits.")).into(),
                    None,
                ));
            }
        }
        None => body.extend(kit::skeleton_rows(l, c.phase(), 2, ui::METRIC_H + CAPTION_H)),
        Some(Err(e)) => {
            let retry = kit::action(l, icons::REFRESH, t!("Tentar de novo", "Try again"), Some(Msg::Retry), false).width(kit::BUTTON_WIDE_W);
            body.push(kit::notice(l, icons::WARNING, t!("Não deu para ler o settings.json", "Couldn't read settings.json"), ui::caption(l, e.as_str()).color(l.critical()).into(), Some(retry.into())));
        }
        Some(Ok(Line::Ours)) => {
            body.extend(limits_body(c, l, now));
            // Claude Code do WSL (distro rodando) ainda sem a nossa status line: pede para ligar lá também.
            if let Some(w) = &c.wsl
                && let Ok(other) = &w.line
                && *other != Line::Ours
            {
                body.push(turn_on_notice(c, l, other, true));
            }
        }
        Some(Ok(other)) => body.push(turn_on_notice(c, l, other, false)),
    }
    // Codex: os limites que ele grava nos próprios arquivos de sessão (sem status line).
    if let Some(cx) = codex {
        let w = |x: Option<crate::codex::Window>| x.and_then(|w| w.resets_at.map(|r| Window { pct: w.pct, resets_at: r }));
        body.push(kit::subheader(l, "Codex"));
        body.extend(window_rows(c, l, t!("Sessão", "Session"), t!("Janela de 5 h", "5-hour window"), w(cx.primary), now));
        body.extend(window_rows(c, l, t!("Semana", "Week"), t!("Janela de 7 dias", "7-day window"), w(cx.secondary), now));
    }
    kit::panel(l, head, body)
}

/// Status line ainda não é a nossa: ligar (com confirmação inline). `wsl_only` = o Windows já está ligado.
fn turn_on_notice<'a>(c: &'a Claude, l: &Look, other: &'a Line, wsl_only: bool) -> Element<'a, Msg> {
    if let Some(t) = c.toggling {
        let (title, desc) = match t {
            Toggle::On => (t!("Ligando…", "Turning on…"), t!("Gravando o settings.json do Claude Code.", "Writing Claude Code's settings.json.")),
            Toggle::Off => (t!("Desligando…", "Turning off…"), t!("Devolvendo a status line anterior.", "Restoring the previous status line.")),
        };
        return kit::notice(l, icons::INFO, title, kit::busy(l, desc, c.phase()), None);
    }
    let wsl = c.wsl.is_some();
    if c.confirm {
        let desc = match (other, wsl_only, wsl) {
            (Line::Other(_), _, _) => t!(
                "Substitui a sua status line atual (fica guardada; desligar devolve). Backup antes de gravar.",
                "Replaces your current status line (it's kept; turning off brings it back). Backs up before writing."
            ),
            (_, true, _) => t!("Grava a statusLine no ~/.claude/settings.json do WSL, com backup antes.", "Writes statusLine to ~/.claude/settings.json in WSL, with a backup first."),
            (_, false, true) => t!(
                "Grava a statusLine no ~/.claude/settings.json do Windows e do WSL, com backup antes.",
                "Writes statusLine to ~/.claude/settings.json in Windows and WSL, with a backup first."
            ),
            _ => t!("Grava a statusLine em ~/.claude/settings.json, com backup antes.", "Writes statusLine to ~/.claude/settings.json, with a backup first."),
        };
        let buttons = Row::new()
            .push(kit::action(l, icons::CHECK, t!("Ligar", "Turn on"), Some(Msg::TurnOn), true).width(CONFIRM_W))
            .push(kit::action(l, icons::CLOSE, t!("Cancelar", "Cancel"), Some(Msg::CancelTurnOn), false).width(CONFIRM_W))
            .spacing(ui::GAP);
        return Column::new()
            .push(kit::notice(l, icons::INFO, t!("Mudar a status line do Claude Code?", "Change the Claude Code status line?"), ui::caption(l, desc).into(), None))
            .push(indented(buttons, ui::CONTROL_H + ui::GAP))
            .into();
    }
    let (title, desc) = match (other, wsl_only) {
        (_, true) => (t!("Claude Code do WSL", "Claude Code in WSL"), t!("Ligue a status line lá também para os limites seguirem as sessões do WSL.", "Turn on the status line there too so limits follow your WSL sessions.")),
        (Line::Other(_), _) => (
            t!("Ligar a status line", "Turn on the status line"),
            t!("Os limites vêm da status line do Claude Code. Hoje ela é outra.", "Limits come from the Claude Code status line. Right now it's a different one."),
        ),
        _ => (t!("Ligar a status line", "Turn on the status line"), t!("Os limites vêm da status line do Claude Code.", "Limits come from the Claude Code status line.")),
    };
    kit::notice(l, icons::INFO, title, ui::caption(l, desc).into(), Some(kit::action(l, icons::PLAY, t!("Ligar", "Turn on"), Some(Msg::AskTurnOn), true).width(CONFIRM_W).into()))
}

fn limits_body<'a>(c: &'a Claude, l: &Look, now: i64) -> Vec<Element<'a, Msg>> {
    let Some(s) = &c.status else {
        return vec![kit::notice(
            l,
            icons::INFO,
            t!("Aguardando o Claude Code", "Waiting for Claude Code"),
            ui::caption(l, t!("Os limites aparecem na próxima resposta de uma sessão.", "Limits show up on a session's next reply.")).into(),
            None,
        )];
    };
    if s.five_hour.is_none() && s.seven_day.is_none() {
        return vec![kit::notice(
            l,
            icons::INFO,
            t!("Sem limites nesta conta", "No limits on this account"),
            ui::caption(l, t!("O Claude Code só informa limites para assinaturas Pro e Max.", "Claude Code only reports limits for Pro and Max plans.")).into(),
            None,
        )];
    }
    let mut v = window_rows(c, l, t!("Sessão", "Session"), t!("Janela de 5 h", "5-hour window"), s.five_hour, now);
    v.extend(window_rows(c, l, t!("Semana", "Week"), t!("Janela de 7 dias", "7-day window"), s.seven_day, now));
    v
}

/// Uma janela de limite no formato da linha de Memória da Dev: rótulo, % na coluna de valores (cor de
/// nível só ≥ 80%) e barra; embaixo, a janela e quando renova. Reset já passou = 0% "Renovou…".
fn window_rows<'a>(c: &Claude, l: &Look, label: &'a str, span: &'a str, w: Option<Window>, now: i64) -> Vec<Element<'a, Msg>> {
    let (pct, note, frac) = match w {
        Some(w) if w.resets_at > now => (format!("{:.0}%", w.pct), fmt(t!("{} · renova {}", "{} · resets {}"), &[&span, &at(c, w.resets_at, now)]), w.pct / 100.0),
        Some(w) => ("0%".to_owned(), fmt(t!("{} · renovou {}", "{} · reset {}"), &[&span, &at(c, w.resets_at, now)]), 0.0),
        None => ("—".to_owned(), fmt(t!("{} · sem dado ainda", "{} · no data yet"), &[&span]), 0.0),
    };
    let value_color = if frac >= 0.8 { l.level(frac) } else { l.text() };
    let value = container(ui::body(l, pct).color(value_color)).width(VALUE_W).align_right(VALUE_W);
    let name = container(ui::body(l, label).color(l.text_secondary()).wrapping(Wrapping::None)).width(LABEL_W);
    let bar = container(ui::meter(l, frac, l.level(frac))).width(Length::Fill).center_y(ui::METRIC_H);
    let top = Row::new().push(Space::new().width(ui::LIST_LEAD)).push(name).push(value).push(bar).spacing(ui::PAD).align_y(Alignment::Center);
    vec![kit::line(top, ui::METRIC_H), indented(one_line(ui::caption(l, note).color(l.text_tertiary())), CAPTION_H)]
}

/// Quando renova, com "às" ("às 15:30", "amanhã às 09:00"; vazio sem relógio).
fn at(c: &Claude, ts: i64, now: i64) -> String {
    c.moment(ts, now).map(crate::data::When::at).unwrap_or_default()
}

fn sessions_panel<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    let open = c.usage.as_ref().map_or(0, |u| u.sessions.iter().filter(|s| s.live.is_some()).count());
    let meta = match open {
        0 => None,
        1 => Some(kit::status(l, l.accent, t!("1 aberta", "1 open"))),
        n => Some(kit::status(l, l.accent, fmt(t!("{} abertas", "{} open"), &[&n]))),
    };
    let head = kit::header(l, icons::HISTORY, t!("Sessões", "Sessions"), meta, None);
    let mut body: Vec<Element<'a, Msg>> = error_row(c, l, Place::Sessions).into_iter().collect();
    match &c.usage {
        None => body.extend(kit::skeleton_rows(l, c.phase(), 4, ui::ROW_H_2)),
        Some(u) if u.sessions.is_empty() => body.push(kit::notice(
            l,
            icons::INFO,
            t!("Nenhuma sessão ainda", "No sessions yet"),
            ui::caption(l, t!("As sessões dos seus agentes de IA aparecem aqui.", "Your AI agents' sessions show up here.")).into(),
            None,
        )),
        Some(u) => {
            // Fixadas no topo; com alguma, as outras ganham o subcabeçalho "Recentes".
            let pinned: Vec<&SessionRow> = u.sessions.iter().filter(|s| s.pinned).collect();
            if !pinned.is_empty() {
                body.push(kit::subheader(l, t!("Fixadas", "Pinned")));
                body.extend(pinned.into_iter().map(|s| session_row(c, l, s)));
                body.push(kit::subheader(l, t!("Recentes", "Recent")));
            }
            body.extend(u.sessions.iter().filter(|s| !s.pinned).map(|s| session_row(c, l, s)));
        }
    }
    fill_panel(l, head, body)
}

/// A linha com o título virado campo: ✓ e × no lugar das ações, e na 2ª linha o que cada tecla faz.
fn rename_row<'a>(l: &Look, s: &'a SessionRow, value: &'a str) -> Element<'a, Msg> {
    let hint = t!("Enter salva · Esc cancela · vazio restaura", "Enter saves · Esc cancels · empty resets");
    let original = if s.original.is_empty() { t!("Sem título", "Untitled") } else { s.original.as_str() };
    let (text, faint, accent) = (l.text(), l.text_tertiary(), l.accent);
    let field = text_input(original, value)
        .id(iced::widget::Id::new(crate::ID_RENAME))
        .on_input(Msg::RenameInput)
        .on_submit(Msg::RenameDone)
        .font(ui::FONT)
        .size(ui::BODY.0)
        .line_height(iced::widget::text::LineHeight::Absolute(ui::BODY.1.into()))
        .padding(0)
        .style(move |_, _| text_input::Style { background: Background::Color(Color::TRANSPARENT), border: Border::default(), icon: faint, placeholder: faint, value: text, selection: Color { a: 0.35, ..accent } });
    let body = Column::new().push(field).push(one_line(ui::caption(l, hint).color(l.text_secondary()))).width(Length::Fill);
    let actions = Row::new()
        .push(kit::tip(l, kit::icon_button(l, icons::CHECK, l.accent, Some(Msg::RenameDone)), t!("Salvar o nome", "Save the name")))
        .push(kit::tip(l, kit::icon_button(l, icons::CLOSE, l.text_secondary(), Some(Msg::RenameCancel)), t!("Cancelar", "Cancel")))
        .spacing(ui::SPACE_XS)
        .align_y(Alignment::Center);
    kit::line(Row::new().push(lead(icons::icon(icons::EDIT, ui::ICON, l.accent))).push(body).push(actions).spacing(ui::PAD).align_y(Alignment::Center), ui::ROW_H_2)
}

fn session_row<'a>(c: &'a Claude, l: &Look, s: &'a SessionRow) -> Element<'a, Msg> {
    if let Some((_, value)) = c.rename.as_ref().filter(|(id, _)| *id == s.id) {
        return rename_row(l, s, value);
    }
    // Sem título gerado: "Sem título" apagado e o projeto vai para a 2ª linha (desempata sessões iguais).
    let title = if s.title.is_empty() { ui::body(l, t!("Sem título", "Untitled")).color(l.text_secondary()) } else { ui::body(l, s.title.as_str()) };
    let mut parts: Vec<&str> = Vec::new();
    if s.kind != agents::Kind::Claude {
        parts.push(s.kind.name());
    }
    if s.wsl {
        parts.push("WSL");
    }
    parts.push(&s.project);
    // Uma alocação por linha (a lista é refeita a cada redesenho): o horário é escrito direto.
    let mut second = String::with_capacity(64);
    let add = |second: &mut String, p: std::fmt::Arguments| {
        use std::fmt::Write as _;
        let _ = write!(second, "{}{p}", if second.is_empty() { "" } else { " · " });
    };
    for p in parts.iter().filter(|p| !p.is_empty()) {
        add(&mut second, format_args!("{p}"));
    }
    match (s.live, s.when) {
        (Some(true), _) => add(&mut second, format_args!("{}", t!("trabalhando", "working"))),
        (Some(false), _) => add(&mut second, format_args!("{}", t!("aguardando", "waiting"))),
        (None, Some(w)) => add(&mut second, format_args!("{w}")),
        (None, None) => {}
    }
    // Por último: em ilha estreita, é o modelo que corta, não o horário.
    if !s.model.is_empty() {
        add(&mut second, format_args!("{}", s.model));
    }
    // Estado só nas abertas (bolinha); fechadas, caixa vazia.
    let dot: Element<'a, Msg> = match s.live {
        Some(true) => ui::dot(l.accent, ui::DOT),
        Some(false) => ui::dot(l.text_tertiary(), ui::DOT),
        None => Space::new().width(ui::LIST_LEAD).into(),
    };
    let text = Column::new().push(one_line(title)).push(one_line(ui::caption(l, second).color(l.text_secondary()))).width(Length::Fill);
    let action: Element<'a, Msg> = if s.live.is_some() {
        Space::new().width(kit::ICON_BUTTON).into()
    } else {
        kit::tip(l, kit::icon_button(l, icons::PLAY, l.text_secondary(), Some(Msg::Resume(s.id.clone()))), t!("Retomar no Terminal", "Resume in Terminal"))
    };
    // Fixada: alfinete cheio no destaque (é estado); solta: contorno terciário, discreto.
    let pin = if s.pinned {
        kit::tip(l, kit::icon_button(l, icons::PINNED, l.accent, Some(Msg::Pin(s.id.clone()))), t!("Soltar", "Unpin"))
    } else {
        kit::tip(l, kit::icon_button(l, icons::PIN, l.text_tertiary(), Some(Msg::Pin(s.id.clone()))), t!("Fixar no topo", "Pin to top"))
    };
    let edit = kit::tip(l, kit::icon_button(l, icons::EDIT, l.text_tertiary(), Some(Msg::Rename(s.id.clone()))), t!("Renomear", "Rename"));
    let actions = Row::new().push(edit).push(pin).push(action).spacing(ui::SPACE_XS).align_y(Alignment::Center);
    kit::line(Row::new().push(lead(dot)).push(text).push(actions).spacing(ui::PAD).align_y(Alignment::Center), ui::ROW_H_2)
}
