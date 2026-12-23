//! Aba Geral (Sistema + Portas) e o painel WSL de Desenvolvimento › WSL (estado, memória, terminal,
//! segurar ⏻). Também o aviso "WSL desligado" das outras abas.
use crate::hold::{self, Target};
use crate::{Msg, Nilo, SPIN, WslOp, frac, gib, gib_n, pct};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::icons::{self, Icon};
use frog_devland_ui::{self as ui, Look, kit};
use frog_devland_win::sysinfo::{Sample, Wsl};
use iced::widget::{Row, container};
use iced::{Alignment, Element, Length};

/// Colunas da linha de métrica: rótulo (com a temperatura da GPU) e valor (alinhado à direita).
const LABEL_W: f32 = ui::METRIC_LABEL_W;
const VALUE_W: f32 = ui::METRIC_VALUE_W;

/// Linha do painel Portas: do Windows (tabela TCP) ou publicada por um container.
#[derive(Clone, Copy)]
enum PortRow<'a> {
    Win(&'a crate::Port),
    Docker(u16, &'a crate::docker::Container),
}

impl PortRow<'_> {
    fn port(&self) -> u16 {
        match self {
            Self::Win(p) => p.port,
            Self::Docker(p, _) => *p,
        }
    }
}

impl Nilo {
    /// Painéis da aba Geral.
    pub(crate) fn general(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let s = self.last.unwrap_or_default();
        let mut v: Vec<_> = self.update_notice(l).into_iter().collect();
        v.extend([self.system_panel(l, &s), self.ports_panel(l)]);
        v
    }

    /// Painel WSL; `extra` = linhas de informação entre o estado e os botões (largura toda).
    pub(crate) fn wsl_panel<'a>(&'a self, l: &Look, w: Wsl, extra: Vec<Element<'a, Msg>>) -> Element<'a, Msg> {
        let (dot, state) = match (self.wsl_op, w.running) {
            (WslOp::Stopping(_), _) => (l.caution(), t!("Desligando…", "Turning off…")),
            (WslOp::Starting(_), false) => (l.caution(), t!("Ligando…", "Turning on…")),
            (_, true) => (l.accent, t!("Ligado", "On")),
            _ => (l.text_tertiary(), t!("Desligado", "Off")),
        };
        // Estado no padrão único (bolinha + estado depois do título), igual ao Android Studio.
        let head = kit::header(l, icons::TERMINAL, self.title.as_str(), Some(kit::status(l, dot, state)), None);
        // Linha de estado: memória, ou a barra enquanto liga/desliga.
        let info: Element<'_, Msg> = match (self.wsl_op, w.running, w.mem) {
            (WslOp::Stopping(_), ..) => kit::busy(l, t!("Encerrando as distros…", "Shutting down the distros…"), self.phase(SPIN)),
            (WslOp::Starting(_), false, _) => kit::busy(l, t!("Iniciando a distro…", "Starting the distro…"), self.phase(SPIN)),
            (_, true, Some(m)) => ui::caption(l, fmt(t!("{} em uso", "{} in use"), &[&gib(m)])).into(),
            (_, true, None) => ui::caption(l, t!("Em execução", "Running")).into(),
            _ => ui::caption(l, t!("Ligue para usar o Docker e as pastas do WSL", "Turn it on to use Docker and the WSL folders")).into(),
        };
        let mem = match (self.wsl_op, w.mem, self.wsl_limit()) {
            (WslOp::Stopping(_), ..) => None,
            (_, Some(m), Some(limit)) if w.running => Some(crate::views_dev::usage_row(l, t!("Memória", "Memory"), m, limit, l.level(frac(m, limit)))),
            _ => None,
        };
        let info = container(info).padding(iced::Padding { left: ui::LIST_LEAD + ui::PAD, ..iced::Padding::ZERO });
        let stopping = matches!(self.wsl_op, WslOp::Stopping(_));
        let first = if w.running {
            // O perfil do Windows Terminal fica na dica.
            kit::tip(l, action(l, icons::TERMINAL, t!("Abrir terminal", "Open terminal"), (!stopping).then_some(Msg::Terminal), true).width(Length::Fill), self.cfg.terminal_profile.as_str())
        } else {
            // Ligar só depois de ler o ambiente (o `wsl.exe` de uma máquina sem WSL ofereceria instalar).
            action(l, icons::PLAY, t!("Ligar", "Turn on"), (self.wsl_op == WslOp::Idle && self.env.is_some()).then_some(Msg::StartWsl), true).width(Length::Fill).into()
        };
        let mut buttons = Row::new().push(first).spacing(ui::GAP).align_y(Alignment::Center);
        if w.running && !stopping {
            let p = hold::progress(self.hold.as_ref(), &Target::Wsl);
            buttons = buttons.push(hold::framed(l, icons::POWER, t!("Segure para desligar", "Hold to turn off"), p, Msg::HoldStart(Target::Wsl), Msg::HoldEnd));
        }
        // Informações (extra) antes dos botões; os botões ocupam a largura toda (como os Atalhos).
        let mut body = vec![mem.unwrap_or_else(|| kit::line(info, 24.0))];
        body.extend(extra);
        body.extend(self.launch_note(l));
        body.push(kit::line(buttons, ui::CONTROL_H + ui::GAP));
        kit::panel(l, head, body)
    }

    /// Erro ao abrir um terminal/programa, na linha de texto do painel do botão (como o erro do Compactar).
    pub(crate) fn launch_note(&self, l: &Look) -> Option<Element<'_, Msg>> {
        self.launch_error.as_deref().map(|e| error_line(l, e))
    }

    /// Limite de memória do WSL (`memory=` do `.wslconfig`), se legível.
    pub(crate) fn wsl_limit(&self) -> Option<u64> {
        self.dev.info.memory.as_deref().and_then(crate::dev::size_bytes)
    }

    fn system_panel(&self, l: &Look, s: &Sample) -> Element<'_, Msg> {
        let head = kit::header(l, icons::ACTIVITY, t!("Sistema", "System"), None, None);
        let spark = |v: Vec<f32>| ui::sparkline(l, v, l.accent, ui::SPARK_H);
        // O gráfico fica no destaque; a partir de 80% o valor leva a cor do nível (nas barras, é a barra).
        let hot = |f: f32| (f >= 0.8).then(|| l.level(f));
        let (ru, rt) = s.ram;
        let ram_f = frac(ru, rt);
        let mut rows = vec![
            metric(l, "CPU", None, pct(s.cpu), hot(s.cpu), spark(self.cpu.ordered())),
            match s.gpu {
                Some(g) => metric(l, "GPU", s.gpu_temp.map(|t| format!("{t} °C")), pct(g), hot(g), spark(self.gpu.ordered())),
                // Gráfico vazio (mesma altura): nada pula se a GPU aparecer depois.
                None => metric(l, "GPU", None, "—".to_owned(), None, spark(Vec::new())),
            },
            metric(l, t!("Memória", "Memory"), None, format!("{} / {}", gib_n(ru), gib(rt)), None, ui::meter(l, ram_f, l.level(ram_f))),
        ];
        if let Some((used, total)) = s.vram {
            let f = total.map_or(0.0, |t| frac(used, t));
            let value = match total {
                Some(t) => format!("{} / {}", gib_n(used), gib(t)),
                None => gib(used),
            };
            rows.push(metric(l, "VRAM", None, value, None, ui::meter(l, f, l.level(f))));
        }
        kit::panel(l, head, rows)
    }

    /// Portas em escuta (lidas a cada 5 s com a aba à vista): `:porta`, processo; abrir no navegador;
    /// segurar para encerrar (só processos do Windows: as do WSL/Docker vêm de um repasse).
    /// Com a rede `mirrored`, as portas publicadas do Docker não aparecem na tabela do Windows: entram aqui
    /// pela lista de containers (já mantida pelo `docker events`), com o nome do container.
    fn ports_panel(&self, l: &Look) -> Element<'_, Msg> {
        let docker = self.docker_ports();
        let rows: Option<Vec<PortRow<'_>>> = self.ports.as_ref().map(|v| {
            let mut r: Vec<PortRow<'_>> = docker.iter().map(|&(port, c)| PortRow::Docker(port, c)).collect();
            // A do repasse do WSL some se o Docker já explica a porta.
            r.extend(v.iter().filter(|p| !(crate::is_wsl_port(p) && docker.iter().any(|(d, _)| *d == p.port))).map(PortRow::Win));
            r.sort_by_key(PortRow::port);
            r
        });
        let meta = rows.as_ref().filter(|v| !v.is_empty()).map(|v| kit::meta(l, fmt(t!("{} em escuta", "{} listening"), &[&v.len()])));
        let head = kit::header(l, icons::GLOBE, t!("Portas", "Ports"), meta, None);
        let body: Vec<Element<'_, Msg>> = match rows {
            None => kit::skeleton_rows(l, self.phase(crate::SHINE), 2, ui::ROW_H_1),
            Some(v) if v.is_empty() => vec![kit::notice(l, icons::INFO, t!("Nenhuma porta em uso", "No ports in use"), ui::caption(l, t!("Servidores locais aparecem aqui.", "Local servers show up here.")).into(), None)],
            Some(v) => v.into_iter().map(|r| self.port_row(l, r)).collect(),
        };
        kit::panel_ext(l, head, body, self.stretch)
    }

    /// Portas TCP publicadas dos containers ativos (sem repetir), com o container.
    fn docker_ports(&self) -> Vec<(u16, &crate::docker::Container)> {
        let crate::docker::State::Ready(cs) = &self.docker.state else { return Vec::new() };
        if !self.docker_ready() {
            return Vec::new();
        }
        let mut out: Vec<(u16, &crate::docker::Container)> = Vec::new();
        for c in cs.iter().filter(|c| c.running()) {
            for h in c.ports.iter().filter(|p| p.proto == "tcp").filter_map(|p| p.host) {
                if !out.iter().any(|(p, _)| *p == h) {
                    out.push((h, c));
                }
            }
        }
        out
    }

    fn port_row<'a>(&'a self, l: &Look, r: PortRow<'a>) -> Element<'a, Msg> {
        let port = r.port();
        // Quem: processo do Windows, container (Docker) ou repasse do WSL sem container conhecido.
        let (who, target, tip) = match r {
            PortRow::Docker(_, c) => (format!("{} · Docker", c.name), Some(Target::Container(c.id.clone())), t!("Segure para parar o container", "Hold to stop the container")),
            // Repasse do WSL ou do Docker Desktop (com o Docker no Windows, é dele).
            PortRow::Win(p) if crate::is_wsl_port(p) => (crate::port_owner(&p.name, matches!(self.eff.docker, frog_devland_env::Docker::Windows(_)), self.eff.wsl).to_owned(), None, ""),
            PortRow::Win(p) => (p.name.trim_end_matches(".exe").to_owned(), Some(Target::Process(p.pid)), t!("Segure para encerrar o processo", "Hold to end the process")),
        };
        let text = Row::new()
            .push(ui::strong(l, format!(":{port}")).width(56))
            .push(container(ui::caption(l, who).wrapping(iced::widget::text::Wrapping::None)).width(Length::Fill).clip(true))
            .spacing(ui::PAD)
            .align_y(Alignment::Center);
        let open = kit::tip(l, kit::icon_button(l, icons::GLOBE, l.text_secondary(), Some(Msg::Docker(crate::docker::Msg::Port(port)))), t!("Abrir no navegador", "Open in browser"));
        let kill: Element<'a, Msg> = match target {
            None => iced::widget::Space::new().width(kit::ICON_BUTTON).into(),
            Some(t) => {
                let prog = hold::progress(self.hold.as_ref(), &t);
                hold::icon(l, icons::STOP, tip, prog, Msg::HoldStart(t), Msg::HoldEnd)
            }
        };
        let dot = container(ui::dot(l.accent, ui::DOT)).center(ui::LIST_LEAD);
        kit::line(Row::new().push(dot).push(text).push(open).push(kill).spacing(ui::PAD).align_y(Alignment::Center), ui::ROW_H_1)
    }

    /// Aviso das abas que dependem do WSL (Docker, Projetos › WSL): desligado (com "Ligar"), ligando ou
    /// desligando (legenda vira barra).
    pub(crate) fn wsl_notice<'a>(&self, l: &Look, desc: &'a str) -> Element<'a, Msg> {
        match self.wsl_op {
            WslOp::Stopping(_) => kit::notice(l, icons::POWER, t!("Desligando o WSL…", "Turning off WSL…"), kit::busy(l, t!("Encerrando as distros.", "Shutting down the distros."), self.phase(SPIN)), None),
            WslOp::Starting(_) => kit::notice(l, icons::POWER, t!("Ligando o WSL…", "Turning on WSL…"), kit::busy(l, t!("Aguarde a distro subir.", "Wait for the distro to start."), self.phase(SPIN)), None),
            WslOp::Idle => {
                // Ligar só depois de ler o ambiente (como no painel do WSL).
                let b = action(l, icons::PLAY, t!("Ligar", "Turn on"), self.env.is_some().then_some(Msg::StartWsl), true).width(kit::BUTTON_MID_W);
                kit::notice(l, icons::POWER, t!("WSL desligado", "WSL is off"), ui::caption(l, desc).into(), Some(b.into()))
            }
        }
    }
}

/// Botão compacto (ícone + rótulo, 28). `accent` = principal; `None` = desabilitado.
pub(crate) fn action<'a>(l: &Look, i: Icon, label: &'a str, m: Option<Msg>, accent: bool) -> iced::widget::Button<'a, Msg> {
    kit::action(l, i, label, m, accent)
}

/// Linha de erro (28) alinhada ao texto das linhas, cortada na largura; o texto inteiro na dica.
pub(crate) fn error_line<'a>(l: &Look, e: &'a str) -> Element<'a, Msg> {
    let r = Row::new()
        .push(iced::widget::Space::new().width(ui::LIST_LEAD))
        .push(container(ui::caption(l, e).color(l.critical()).wrapping(iced::widget::text::Wrapping::None)).width(Length::Fill).clip(true))
        .spacing(ui::PAD);
    kit::tip(l, kit::line(r, ui::METRIC_H), e)
}

/// Botão dos avisos que se resolvem no `config.toml`.
pub(crate) fn open_config<'a>(l: &Look) -> Element<'a, Msg> {
    action(l, icons::DOC, t!("Abrir config", "Open config"), Some(Msg::Options(crate::options::Msg::OpenConfig)), false).width(kit::BUTTON_WIDE_W).into()
}

/// Linha de métrica (28): rótulo secundário (+ extra terciário), valor alinhado à direita, gráfico/barra.
fn metric<'a>(l: &Look, label: &'static str, extra: Option<String>, value: String, color: Option<iced::Color>, graph: Element<'a, Msg>) -> Element<'a, Msg> {
    let mut name = Row::new().push(ui::body(l, label).color(l.text_secondary())).spacing(ui::SPACE_XS + ui::SPACE_XXS).align_y(Alignment::Center);
    if let Some(x) = extra {
        name = name.push(ui::caption(l, x).color(l.text_tertiary()));
    }
    let value = container(ui::body(l, value).color(color.unwrap_or(l.text()))).width(VALUE_W).align_right(VALUE_W);
    // Caixa à esquerda vazia: o rótulo começa no mesmo x do título "Sistema" e das linhas das outras abas.
    let row = Row::new().push(iced::widget::Space::new().width(ui::LIST_LEAD)).push(container(name).width(LABEL_W)).push(value).push(container(graph).width(Length::Fill).center_y(ui::SPARK_H)).spacing(ui::PAD).align_y(Alignment::Center);
    kit::line(row, ui::METRIC_H)
}
