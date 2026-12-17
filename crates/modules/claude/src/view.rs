//! Tela da Claude Land no padrão da Dev (`docs/DESIGN.md`): cartão "Limites" fixo no topo (linhas de métrica
//! como a de Memória da aba Sistema), seletor Uso | Sessões e o cartão da sub-aba esticado até o fim da
//! ilha (só ele rola).
use crate::data::{self, DayBar, SessionRow, Usage};
use crate::settings::Line;
use crate::{Claude, Msg, Place, Tab, Toggle};
use claude_status::Window;
use frog_devland_ui::icons;
use frog_devland_ui::{self as ui, Look, kit};
use iced::alignment::Vertical;
use iced::widget::text::Wrapping;
use iced::widget::{Column, Row, Space, container};
use iced::{Alignment, Background, Border, Color, Element, Length};

/// Colunas da linha de métrica (as mesmas da aba Sistema da Dev): rótulo e valor alinhado à direita.
const LABEL_W: f32 = ui::METRIC_LABEL_W;
const VALUE_W: f32 = ui::METRIC_VALUE_W;
/// Coluna dos valores à direita (tokens de projeto).
const TOKENS_W: f32 = 72.0;
/// Altura do gráfico de barras.
const CHART_H: f32 = 56.0;
/// Recuo do conteúdo sem caixa à esquerda (alinha com o título do cartão).
const INDENT: f32 = ui::LIST_LEAD + ui::PAD;
/// Altura de uma linha de legenda (`CAPTION`).
const CAPTION_H: f32 = ui::CAPTION.1;
/// Largura dos botões da confirmação (ícone + rótulo cabem sem apertar).
const CONFIRM_W: f32 = kit::BUTTON_W + 16.0;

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

pub fn view<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    let sel = match c.tab {
        Tab::Usage => 0,
        Tab::Sessions => 1,
    };
    let switch = kit::selector_bar(l, &["Uso", "Sessões"], sel, |i| Msg::Tab(if i == 0 { Tab::Usage } else { Tab::Sessions }));
    let rest = match c.tab {
        Tab::Usage => usage_panel(c, l),
        Tab::Sessions => sessions_panel(c, l),
    };
    Column::new().push(limits_panel(c, l)).push(switch).push(rest).spacing(ui::GAP).height(Length::Fill).into()
}

fn limits_panel<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    let now = data::now();
    let ours = matches!(c.line, Some(Ok(Line::Ours)));
    let model = c.status.as_ref().map(|s| s.model.as_str()).filter(|m| !m.is_empty());
    let meta = match (c.plan.as_deref(), model) {
        (Some(p), Some(m)) => Some(format!("{p} · {m}")),
        (Some(p), None) => Some(p.to_owned()),
        (None, Some(m)) => Some(m.to_owned()),
        (None, None) => None,
    };
    let mut trailing = Row::new().spacing(ui::GAP).align_y(Alignment::Center);
    if ours && let Some(s) = &c.status {
        trailing = trailing.push(ui::caption(l, format!("dados de {}", data::when(s.at, now))).color(l.text_tertiary()).wrapping(Wrapping::None));
    }
    if ours {
        trailing = trailing.push(kit::tip(l, kit::icon_button(l, icons::MORE, l.text_secondary(), c.toggling.is_none().then_some(Msg::Menu)), "Mais opções"));
    }
    // Meta numa linha só, cortada antes das ações (ilha estreita).
    let meta: Option<Element<'a, Msg>> = meta.map(|m| container(ui::caption(l, m).wrapping(Wrapping::None)).width(Length::Fill).clip(true).into());
    let head = kit::header(l, icons::GAUGE, "Limites", meta, Some(trailing.into()));
    let mut body: Vec<Element<'a, Msg>> = Vec::new();
    body.extend(error_row(c, l, Place::Limits));
    match &c.line {
        // Esqueleto na altura do corpo pronto (duas janelas): nada pula ao carregar.
        _ if !c.ready => body.extend(kit::skeleton_rows(l, c.phase(), 2, ui::METRIC_H + CAPTION_H)),
        None => body.extend(kit::skeleton_rows(l, c.phase(), 2, ui::METRIC_H + CAPTION_H)),
        Some(Err(e)) => {
            let retry = kit::action(l, icons::REFRESH, "Tentar de novo", Some(Msg::Retry), false).width(kit::BUTTON_WIDE_W);
            body.push(kit::notice(l, icons::WARNING, "Não deu para ler o settings.json", ui::caption(l, e.as_str()).color(l.critical()).into(), Some(retry.into())));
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
    kit::panel(l, head, body)
}

/// Status line ainda não é a nossa: ligar (com confirmação inline). `wsl_only` = o Windows já está ligado.
fn turn_on_notice<'a>(c: &'a Claude, l: &Look, other: &'a Line, wsl_only: bool) -> Element<'a, Msg> {
    if let Some(t) = c.toggling {
        let (title, desc) = match t {
            Toggle::On => ("Ligando…", "Gravando o settings.json do Claude Code."),
            Toggle::Off => ("Desligando…", "Devolvendo a status line anterior."),
        };
        return kit::notice(l, icons::INFO, title, kit::busy(l, desc, c.phase()), None);
    }
    let wsl = c.wsl.is_some();
    if c.confirm {
        let desc = match (other, wsl_only, wsl) {
            (Line::Other(_), _, _) => "Substitui a sua status line atual (fica guardada; desligar devolve). Backup antes de gravar.",
            (_, true, _) => "Grava a statusLine no ~/.claude/settings.json do WSL, com backup antes.",
            (_, false, true) => "Grava a statusLine no ~/.claude/settings.json do Windows e do WSL, com backup antes.",
            _ => "Grava a statusLine em ~/.claude/settings.json, com backup antes.",
        };
        let buttons = Row::new()
            .push(kit::action(l, icons::CHECK, "Ligar", Some(Msg::TurnOn), true).width(CONFIRM_W))
            .push(kit::action(l, icons::CLOSE, "Cancelar", Some(Msg::CancelTurnOn), false).width(CONFIRM_W))
            .spacing(ui::GAP);
        return Column::new()
            .push(kit::notice(l, icons::INFO, "Mudar a status line do Claude Code?", ui::caption(l, desc).into(), None))
            .push(indented(buttons, ui::CONTROL_H + ui::GAP))
            .into();
    }
    let (title, desc) = match (other, wsl_only) {
        (_, true) => ("Claude Code do WSL", "Ligue a status line lá também para os limites seguirem as sessões do WSL."),
        (Line::Other(_), _) => ("Ligar a status line", "Os limites vêm da status line do Claude Code. Hoje ela é outra."),
        _ => ("Ligar a status line", "Os limites vêm da status line do Claude Code."),
    };
    kit::notice(l, icons::INFO, title, ui::caption(l, desc).into(), Some(kit::action(l, icons::PLAY, "Ligar", Some(Msg::AskTurnOn), true).width(kit::BUTTON_W).into()))
}

fn limits_body<'a>(c: &'a Claude, l: &Look, now: i64) -> Vec<Element<'a, Msg>> {
    let Some(s) = &c.status else {
        return vec![kit::notice(l, icons::INFO, "Aguardando o Claude Code", ui::caption(l, "Os limites aparecem na próxima resposta de uma sessão.").into(), None)];
    };
    if s.five_hour.is_none() && s.seven_day.is_none() {
        return vec![kit::notice(l, icons::INFO, "Sem limites nesta conta", ui::caption(l, "O Claude Code só informa limites para assinaturas Pro e Max.").into(), None)];
    }
    let mut v = window_rows(l, "Sessão", "Janela de 5 h", s.five_hour, now);
    v.extend(window_rows(l, "Semana", "Janela de 7 dias", s.seven_day, now));
    v
}

/// Uma janela de limite no formato da linha de Memória da Dev: rótulo, % na coluna de valores (cor de
/// nível só ≥ 80%) e barra; embaixo, a janela e quando renova. Reset já passou = 0% "Renovou…".
fn window_rows<'a>(l: &Look, label: &'a str, span: &'a str, w: Option<Window>, now: i64) -> Vec<Element<'a, Msg>> {
    let (pct, note, frac) = match w {
        Some(w) if w.resets_at > now => (format!("{:.0}%", w.pct), format!("{span} · renova {}", at(&data::when(w.resets_at, now))), w.pct / 100.0),
        Some(w) => ("0%".to_owned(), format!("{span} · renovou {}", at(&data::when(w.resets_at, now))), 0.0),
        None => ("—".to_owned(), format!("{span} · sem dado ainda"), 0.0),
    };
    let value_color = if frac >= 0.8 { l.level(frac) } else { l.text() };
    let value = container(ui::body(l, pct).color(value_color)).width(VALUE_W).align_right(VALUE_W);
    let name = container(ui::body(l, label).color(l.text_secondary()).wrapping(Wrapping::None)).width(LABEL_W);
    let bar = container(ui::meter(l, frac, l.level(frac))).width(Length::Fill).center_y(ui::METRIC_H);
    let top = Row::new().push(Space::new().width(ui::LIST_LEAD)).push(name).push(value).push(bar).spacing(ui::PAD).align_y(Alignment::Center);
    vec![kit::line(top, ui::METRIC_H), indented(one_line(ui::caption(l, note).color(l.text_tertiary())), CAPTION_H)]
}

/// "15:30" → "às 15:30"; "amanhã 09:00" → "amanhã às 09:00".
fn at(when: &str) -> String {
    match when.rsplit_once(' ') {
        Some((day, hm)) => format!("{day} às {hm}"),
        None => format!("às {when}"),
    }
}

fn usage_panel<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    let meta = kit::tip(l, kit::meta(l, "tokens · 14 dias"), "Entrada, saída e gravação de cache (leituras de cache não contam)");
    let head = kit::header(l, icons::CHART, "Uso", Some(meta), None);
    let body = match &c.usage {
        None => kit::skeleton_rows(l, c.phase(), 3, ui::ROW_H_2),
        Some(u) if u.days.iter().all(|d| d.tokens == 0) => {
            vec![kit::notice(l, icons::INFO, "Sem uso nos últimos 14 dias", ui::caption(l, "As respostas do Claude Code aparecem aqui.").into(), None)]
        }
        Some(u) => usage_body(l, u),
    };
    fill_panel(l, head, body)
}

fn usage_body<'a>(l: &Look, u: &'a Usage) -> Vec<Element<'a, Msg>> {
    let stat = |label: &'a str, n: u64| Row::new().push(ui::body(l, label).color(l.text_secondary())).push(ui::body(l, data::tokens(n))).spacing(ui::SPACE_XS + ui::SPACE_XXS).align_y(Alignment::Center);
    let stats = Row::new().push(stat("Hoje", u.today)).push(stat("7 dias", u.week)).spacing(ui::PAD + ui::GAP).align_y(Alignment::Center);
    let mut v = vec![indented(stats, ui::METRIC_H), indented(chart(l, &u.days), CHART_H + ui::SPACE_XS)];
    let first = u.days.first().map_or("", |d| d.short.as_str());
    let axis = Row::new().push(ui::caption(l, first).color(l.text_tertiary())).push(Space::new().width(Length::Fill)).push(ui::caption(l, "hoje").color(l.text_tertiary()));
    v.push(indented(axis, CAPTION_H));
    if !u.projects.is_empty() {
        v.push(kit::subheader(l, "Projetos · 7 dias"));
        let top = u.projects.first().map_or(1, |p| p.1.max(1));
        for (name, n) in &u.projects {
            let text = Column::new().push(one_line(ui::body(l, name.as_str()))).push(kit::bar(l, *n as f32 / top as f32, l.accent)).spacing(ui::SPACE_XS + ui::SPACE_XXS).width(Length::Fill);
            // Coluna ordenada: valor em primário (padrão das listas).
            let value = container(ui::body(l, data::tokens(*n))).width(TOKENS_W).align_right(TOKENS_W);
            v.push(kit::line(Row::new().push(lead(icons::icon(icons::FOLDER, ui::ICON, l.text_secondary()))).push(text).push(value).spacing(ui::PAD).align_y(Alignment::Center), ui::ROW_H_2));
        }
    }
    v
}

/// Colunas dos 14 dias (altura relativa ao maior); hoje no destaque cheio, os outros mais leves (no claro um
/// pouco mais fortes, senão somem no cartão branco); dia sem uso = traço no tom do trilho. Dica com o total.
fn chart<'a>(l: &Look, days: &'a [DayBar]) -> Element<'a, Msg> {
    let max = days.iter().map(|d| d.tokens).max().unwrap_or(0).max(1);
    let last = days.len().saturating_sub(1);
    let soft = if l.dark { 0.5 } else { 0.65 };
    let mut row = Row::new().spacing(ui::SPACE_XS).height(CHART_H).width(Length::Fill);
    for (i, d) in days.iter().enumerate() {
        let (h, col) = if d.tokens == 0 {
            (ui::SPACE_XXS, l.track())
        } else {
            let h = (CHART_H * d.tokens as f32 / max as f32).max(ui::SPACE_XS);
            (h, if i == last { l.accent } else { Color { a: l.accent.a * soft, ..l.accent } })
        };
        let bar = container(Space::new().width(Length::Fill).height(h))
            .style(move |_| container::Style { background: Some(Background::Color(col)), border: Border { radius: ui::SPACE_XXS.into(), ..Border::default() }, ..Default::default() });
        let cell = container(bar).width(Length::Fill).height(CHART_H).align_y(Vertical::Bottom);
        row = row.push(kit::tip(l, cell, d.tip.as_str()));
    }
    row.into()
}

fn sessions_panel<'a>(c: &'a Claude, l: &Look) -> Element<'a, Msg> {
    let open = c.usage.as_ref().map_or(0, |u| u.sessions.iter().filter(|s| s.live.is_some()).count());
    let meta = match open {
        0 => None,
        1 => Some(kit::status(l, l.accent, "1 aberta")),
        n => Some(kit::status(l, l.accent, format!("{n} abertas"))),
    };
    let head = kit::header(l, icons::HISTORY, "Sessões", meta, None);
    let mut body: Vec<Element<'a, Msg>> = error_row(c, l, Place::Sessions).into_iter().collect();
    match &c.usage {
        None => body.extend(kit::skeleton_rows(l, c.phase(), 4, ui::ROW_H_2)),
        Some(u) if u.sessions.is_empty() => body.push(kit::notice(l, icons::INFO, "Nenhuma sessão ainda", ui::caption(l, "As sessões do Claude Code aparecem aqui.").into(), None)),
        Some(u) => {
            // Fixadas no topo; com alguma, as outras ganham o subcabeçalho "Recentes".
            let pinned: Vec<&SessionRow> = u.sessions.iter().filter(|s| s.pinned).collect();
            if !pinned.is_empty() {
                body.push(kit::subheader(l, "Fixadas"));
                body.extend(pinned.into_iter().map(|s| session_row(l, s)));
                body.push(kit::subheader(l, "Recentes"));
            }
            body.extend(u.sessions.iter().filter(|s| !s.pinned).map(|s| session_row(l, s)));
        }
    }
    fill_panel(l, head, body)
}

fn session_row<'a>(l: &Look, s: &'a SessionRow) -> Element<'a, Msg> {
    // Sem título gerado: "Sem título" apagado e o projeto vai para a 2ª linha (desempata sessões iguais).
    let title = if s.title.is_empty() { ui::body(l, "Sem título").color(l.text_secondary()) } else { ui::body(l, s.title.as_str()) };
    let mut parts: Vec<&str> = Vec::new();
    if s.wsl {
        parts.push("WSL");
    }
    parts.push(&s.project);
    if !s.model.is_empty() {
        parts.push(&s.model);
    }
    parts.push(match s.live {
        Some(true) => "trabalhando",
        Some(false) => "aguardando",
        None => s.when.as_str(),
    });
    let second = parts.join(" · ");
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
        kit::tip(l, kit::icon_button(l, icons::PLAY, l.text_secondary(), Some(Msg::Resume(s.id.clone()))), "Retomar no Terminal")
    };
    // Fixada: alfinete cheio no destaque (é estado); solta: contorno terciário, discreto.
    let pin = if s.pinned {
        kit::tip(l, kit::icon_button(l, icons::PINNED, l.accent, Some(Msg::Pin(s.id.clone()))), "Soltar")
    } else {
        kit::tip(l, kit::icon_button(l, icons::PIN, l.text_tertiary(), Some(Msg::Pin(s.id.clone()))), "Fixar no topo")
    };
    let actions = Row::new().push(pin).push(action).spacing(ui::SPACE_XS).align_y(Alignment::Center);
    kit::line(Row::new().push(lead(dot)).push(text).push(actions).spacing(ui::PAD).align_y(Alignment::Center), ui::ROW_H_2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn at_reads_naturally() {
        assert_eq!(super::at("15:30"), "às 15:30");
        assert_eq!(super::at("amanhã 09:00"), "amanhã às 09:00");
    }
}
