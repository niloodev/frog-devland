//! "Segure para…": um alvo por vez (desligar, parar ou limpar). Segurar [`HOLD`] dispara; soltar ou
//! sair antes cancela. Botões: emoldurado (WSL), transparente (linhas) e largo (Limpeza).
use frog_devland_ui::icons::{self, Icon};
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::{container, mouse_area, stack};
use iced::{Element, Length};
use std::time::{Duration, Instant};

/// Quanto segurar até disparar.
pub const HOLD: Duration = Duration::from_millis(900);

/// O que será desligado, parado ou limpo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A VM do WSL (`wsl --shutdown`).
    Wsl,
    /// Container Docker (ID completo).
    Container(String),
    /// Emulador Android (serial `emulator-<porta>`).
    Emulator(String),
    /// Processo do Windows dono de uma porta (PID).
    Process(u32),
    /// Projeto do compose (parar todos os containers dele).
    Project(String),
    /// Limpar os caches (aba Limpeza).
    Caches,
    /// Limpar imagens soltas e cache de build do Docker.
    Prune,
    /// Wipe de um emulador (nome do AVD).
    Wipe(String),
    /// Encerrar todos os processos de um executável (aba Processos; nome do `.exe`).
    Group(String),
    /// Parar um serviço do Windows (nome interno).
    Service(String),
}

/// Segurando `target` desde `since`; `p` = progresso 0..1.
#[derive(Debug, Clone, PartialEq)]
pub struct Hold {
    /// Alvo.
    pub target: Target,
    since: Instant,
    /// Progresso 0..1.
    pub p: f32,
}

impl Hold {
    /// Começa agora.
    pub fn new(target: Target, at: Instant) -> Self {
        Self { target, since: at, p: 0.0 }
    }

    /// Avança até `at`; `true` = completou.
    pub fn advance(&mut self, at: Instant) -> bool {
        self.p = (at.saturating_duration_since(self.since).as_secs_f32() / HOLD.as_secs_f32()).min(1.0);
        self.p >= 1.0
    }
}

/// Progresso de `t` se for o alvo segurado (0 se não).
pub fn progress(h: Option<&Hold>, t: &Target) -> f32 {
    h.filter(|h| &h.target == t).map_or(0.0, |h| h.p)
}

/// Liga a face aos eventos de segurar (`press` = começar; soltar/sair = cancelar).
fn wire<'a, M: Clone + 'a>(face: impl Into<Element<'a, M>>, press: M, end: M) -> Element<'a, M> {
    mouse_area(face).on_press(press).on_release(end.clone()).on_exit(end).interaction(iced::mouse::Interaction::Pointer).into()
}

/// Botão de ícone emoldurado (ao lado de botões comuns, ex.: WSL), mesma altura de controle, com dica.
pub fn framed<'a, M: Clone + 'a>(l: &Look, i: Icon, tip: &'a str, p: f32, press: M, end: M) -> Element<'a, M> {
    let holding = p > 0.0;
    let fg = if holding { l.critical() } else { l.text() };
    let face = container(filled(l, p, container(icons::icon(i, ui::ICON, fg)).center(Length::Fill)))
        .width(ui::CONTROL_H)
        .height(ui::CONTROL_H)
        .style(ui::control_surface(l, holding));
    kit::tip(l, wire(kit::hover_veil(l, face), press, end), tip)
}

/// Botão largo para segurar (ícone + rótulo, largura toda), com o preenchimento vermelho.
pub fn wide<'a, M: Clone + 'a>(l: &Look, i: Icon, label: &'a str, p: f32, press: M, end: M) -> Element<'a, M> {
    let holding = p > 0.0;
    let fg = if holding { l.critical() } else { l.text() };
    let content = iced::widget::Row::new().push(icons::icon(i, ui::ICON, fg)).push(ui::body(l, label).color(fg).wrapping(iced::widget::text::Wrapping::None)).spacing(ui::GAP).align_y(iced::Alignment::Center);
    // Rótulo numa linha só, cortado em janela estreita (não estoura a altura do controle).
    let face = container(filled(l, p, container(content).center(Length::Fill).padding([0.0, ui::PAD]).clip(true))).width(Length::Fill).height(ui::CONTROL_H).style(ui::control_surface(l, holding));
    wire(kit::hover_veil(l, face), press, end)
}

/// Conteúdo com o preenchimento vermelho por baixo (o canvas só existe enquanto segura).
fn filled<'a, M: 'a>(l: &Look, p: f32, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    if p > 0.0 { stack![ui::fill_progress(p, l.critical()), content.into()].into() } else { content.into() }
}

/// Lado do quadrado "parar".
const STOP_SIDE: f32 = 10.0;

/// Botão de ícone para segurar (linha de lista), com dica.
pub fn icon<'a, M: Clone + 'a>(l: &Look, i: Icon, tip: &'a str, p: f32, press: M, end: M) -> Element<'a, M> {
    let holding = p > 0.0;
    let fg = if holding { l.critical() } else { l.text_secondary() };
    let [fill, ..] = l.control_fill();
    // Parar = quadrado cheio: o glifo do Windows é vazado e parecia uma caixa de seleção.
    let glyph: Element<'a, M> = if i == icons::STOP {
        container(iced::widget::Space::new().width(STOP_SIDE).height(STOP_SIDE))
            .style(move |_| container::Style { background: Some(iced::Background::Color(fg)), border: iced::Border { radius: (ui::RADIUS_CONTROL / 2.0).into(), ..iced::Border::default() }, ..Default::default() })
            .into()
    } else {
        icons::icon(i, ui::ICON, fg).into()
    };
    let face = container(filled(l, p, container(glyph).center(Length::Fill)))
        .width(kit::ICON_BUTTON)
        .height(kit::ICON_BUTTON)
        .style(move |_| container::Style {
            background: holding.then_some(iced::Background::Color(fill)),
            border: iced::Border { radius: ui::RADIUS_CONTROL.into(), ..iced::Border::default() },
            ..Default::default()
        });
    kit::tip(l, wire(kit::hover_veil(l, face), press, end), tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_and_completes() {
        let t0 = Instant::now();
        let mut h = Hold::new(Target::Wsl, t0);
        assert!(!h.advance(t0 + HOLD / 2));
        assert!((h.p - 0.5).abs() < 0.01);
        assert!(h.advance(t0 + HOLD));
        assert_eq!(progress(Some(&h), &Target::Wsl), 1.0);
        assert_eq!(progress(Some(&h), &Target::Container("x".into())), 0.0);
    }
}
