//! Views da aba Processos: seletor Apps | Processos (SelectorBar); Apps em 2 cartões (Janelas da barra e
//! Bandeja; clique = abrir/frente, botão direito = menu nativo); Processos com cabeçalho de colunas
//! clicável (ordena) e barrinha de uso por linha; segurar ⏹ encerra o grupo.
use crate::hold::{self, Target};
use crate::procs::{self, Shown, Sort, Sub};
use crate::views::row_button;
use crate::{Msg, Nilo, frac};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::icons;
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::image::Handle;
use iced::widget::text::Wrapping;
use iced::widget::{Column, Row, Space, button, container, image, mouse_area};
use iced::{Alignment, Element, Length};

/// Colunas dos valores (alinhados à direita).
const CPU_W: f32 = 52.0;
const MEM_W: f32 = 72.0;
/// Coluna de estado dos serviços ("Em execução").
const STATE_W: f32 = 80.0;
/// Cabeçalho das colunas.
const COLS_H: f32 = 24.0;

/// Ícone do app (`size` DIP) ou o glifo genérico, numa caixa do mesmo tamanho.
fn app_icon<'a>(l: &Look, h: Option<&Handle>, size: f32) -> Element<'a, Msg> {
    let lead: Element<'a, Msg> = match h {
        Some(h) => image(h.clone()).width(size).height(size).into(),
        None => icons::icon(icons::APPS, ui::ICON, l.text_secondary()).into(),
    };
    container(lead).center(size).into()
}

/// Texto numa linha só, cortado na largura disponível.
fn one_line<'a>(t: iced::widget::Text<'a>) -> Element<'a, Msg> {
    container(t.wrapping(Wrapping::None)).width(Length::Fill).clip(true).into()
}

/// Linha de app (ícone grande, nome, 2ª linha): clique = `press`, botão direito = `menu`.
fn app_row<'a>(l: &Look, icon: Option<&Handle>, title: &'a str, second: Element<'a, Msg>, press: Msg, menu: Msg) -> Element<'a, Msg> {
    let text = Column::new().push(one_line(ui::body(l, title))).push(container(second).width(Length::Fill).clip(true)).width(Length::Fill);
    let row = Row::new().push(app_icon(l, icon, ui::ICON_LG)).push(text).spacing(ui::PAD).align_y(Alignment::Center);
    mouse_area(row_button(l, row, ui::ROW_H_3, press)).on_right_press(menu).into()
}

/// Cabeçalho de coluna que ordena: a ativa em texto normal, as outras em terciário (sem seta).
fn sort_cell<'a>(l: &Look, label: &'a str, w: f32, active: bool, m: Msg) -> Element<'a, Msg> {
    let fg = if active { l.text() } else { l.text_tertiary() };
    let t = ui::caption(l, label).color(fg).wrapping(Wrapping::None);
    button(container(t).align_right(Length::Fill).center_y(COLS_H)).width(w).height(COLS_H).padding([0.0, ui::SPACE_XS]).style(kit::row_style(l)).on_press_maybe((!active).then_some(m)).into()
}

/// Sub-abas, na ordem do seletor (rótulo em pt-BR e inglês).
const SUBS: [(Sub, &str, &str); 3] = [(Sub::Apps, "Apps", "Apps"), (Sub::Procs, "Processos", "Processes"), (Sub::Services, "Serviços", "Services")];
/// Largura da caixa de pesquisa no cabeçalho.
const SEARCH_W: f32 = 200.0;

impl Nilo {
    /// Painéis da aba Processos.
    pub(crate) fn procs_view(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let sel = SUBS.iter().position(|(s, ..)| *s == self.procs.sub).unwrap_or(0);
        let switch = kit::selector_bar(l, &SUBS.map(|(_, pt, en)| t!(pt, en)), sel, |i| Msg::Procs(procs::Msg::Sub(SUBS[i].0)));
        // Centrado na altura do 1º cabeçalho (bate com o 1º ícone do trilho): padrão de sub-abas (docs/DESIGN.md).
        let mut out = vec![switch];
        match self.procs.sub {
            Sub::Apps => out.extend([self.windows_panel(l), self.tray_panel(l)]),
            Sub::Procs => out.push(self.procs_panel(l)),
            Sub::Services => out.push(self.services_panel(l)),
        }
        out
    }

    /// Caixa de pesquisa da sub-aba atual (no cabeçalho do cartão).
    fn search(&self, l: &Look, placeholder: &'static str) -> Element<'_, Msg> {
        let p = &self.procs;
        let m = |x| Msg::Procs(x);
        kit::search_box(l, p.query(), placeholder, p.typing, procs::SEARCH_ID, m(procs::Msg::SearchStart), move |s| m(procs::Msg::SearchInput(s)), m(procs::Msg::SearchEnd), m(procs::Msg::SearchClear), SEARCH_W)
    }

    /// Aviso de erro (encerrar/serviço negado) como 1ª linha do painel, enquanto vale.
    fn procs_error(&self, l: &Look) -> Option<Element<'_, Msg>> {
        let e = self.procs.error_text()?;
        Some(kit::notice(l, icons::WARNING, t!("Não foi possível", "Couldn't do it"), ui::caption(l, e).color(l.critical()).into(), None))
    }

    /// Nada passou na pesquisa.
    fn no_match<'a>(l: &Look) -> Element<'a, Msg> {
        kit::notice(l, icons::SEARCH, t!("Nada encontrado", "Nothing found"), ui::caption(l, t!("Tente outro nome.", "Try another name.")).into(), None)
    }

    /// Serviços: estado (bolinha), nome de exibição, nome interno · PID; ▷ inicia, segurar ⏹ para.
    fn services_panel(&self, l: &Look) -> Element<'_, Msg> {
        use frog_devland_win::services::State;
        let p = &self.procs;
        let meta = p.services.as_ref().map(|v| kit::meta(l, fmt(t!("{} em execução · {}", "{} running · {}"), &[&v.iter().filter(|s| s.state == State::Running).count(), &v.len()])));
        let head = kit::header(l, icons::WRENCH, t!("Serviços", "Services"), meta, Some(self.search(l, t!("Pesquisar serviços", "Search services"))));
        let mut body: Vec<Element<'_, Msg>> = self.procs_error(l).into_iter().collect();
        match &p.services {
            None => body.extend(kit::skeleton_rows(l, self.phase(crate::SHINE), 6, ui::ROW_H_2)),
            Some(_) if p.svc_shown.is_empty() => body.push(Self::no_match(l)),
            Some(v) => body.extend(p.svc_shown.iter().filter_map(|&i| v.get(i)).map(|s| {
                let pending = p.svc_pending(&s.name);
                let (dot, state) = match s.state {
                    _ if pending => (l.caution(), t!("Aguarde…", "Please wait…")),
                    State::Running => (l.accent, t!("Em execução", "Running")),
                    State::Stopped => (l.text_tertiary(), t!("Parado", "Stopped")),
                    State::Starting => (l.caution(), t!("Iniciando…", "Starting…")),
                    State::Stopping => (l.caution(), t!("Parando…", "Stopping…")),
                    State::Other => (l.caution(), t!("Pausado", "Paused")),
                };
                let second = if s.pid != 0 { format!("{} · PID {}", s.name, s.pid) } else { s.name.clone() };
                let text = Column::new().push(one_line(ui::body(l, s.display.as_str()))).push(one_line(ui::caption(l, second).color(l.text_secondary()))).width(Length::Fill);
                let action: Element<'_, Msg> = match s.state {
                    State::Running if s.stoppable && !pending => {
                        let t = Target::Service(s.name.clone());
                        let prog = hold::progress(self.hold.as_ref(), &t);
                        hold::icon(l, icons::STOP, t!("Segure para parar", "Hold to stop"), prog, Msg::HoldStart(t), Msg::HoldEnd)
                    }
                    State::Stopped if !pending => kit::tip(l, kit::icon_button(l, icons::PLAY, l.text_secondary(), Some(Msg::Procs(procs::Msg::SvcStart(s.name.clone())))), t!("Iniciar", "Start")),
                    _ => Space::new().width(kit::ICON_BUTTON).into(),
                };
                let row = Row::new()
                    .push(container(ui::dot(dot, ui::DOT)).center(ui::LIST_LEAD))
                    .push(text)
                    .push(container(ui::caption(l, state).color(if s.state == State::Stopped && !pending { l.text_tertiary() } else { l.text_secondary() }).wrapping(Wrapping::None)).width(STATE_W).align_right(STATE_W))
                    .push(action)
                    .spacing(ui::PAD)
                    .align_y(Alignment::Center);
                kit::line(row, ui::ROW_H_2)
            })),
        }
        kit::panel_ext(l, head, body, self.stretch)
    }

    /// Cartão de lista com contagem na meta (`one`/`many` = "1 x"/"N x").
    fn count_meta<'a>(l: &Look, n: usize, one: &str, many: &str) -> Option<Element<'a, Msg>> {
        (n > 0).then(|| kit::meta(l, if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }))
    }

    /// Janelas na barra: clique traz para frente, botão direito abre o menu.
    fn windows_panel(&self, l: &Look) -> Element<'_, Msg> {
        let p = &self.procs;
        let head = kit::header(l, icons::WINDOWS, t!("Janelas", "Windows"), p.apps.as_ref().and_then(|v| Self::count_meta(l, v.len(), t!("aberta", "open"), t!("abertas", "open"))), None);
        let mut body: Vec<Element<'_, Msg>> = self.procs_error(l).into_iter().collect();
        match &p.apps {
            None => body.extend(kit::skeleton_rows(l, self.phase(crate::SHINE), 3, ui::ROW_H_3)),
            Some(v) if v.is_empty() => body.push(kit::notice(l, icons::INFO, t!("Nenhuma janela aberta", "No open windows"), ui::caption(l, t!("Os apps da barra do Windows aparecem aqui.", "Apps on the Windows taskbar show up here.")).into(), None)),
            Some(v) => body.extend(v.iter().map(|w| {
                let who = w.exe.as_ref().and_then(|e| e.file_name()).map(|n| n.to_string_lossy()).unwrap_or_default();
                // Minimizada: a 2ª linha esmaece e diz o estado (como "Parado" no Docker).
                let second: Element<'_, Msg> = if w.minimized {
                    Row::new()
                        .push(ui::caption(l, who).color(l.text_tertiary()).wrapping(Wrapping::None))
                        .push(ui::caption(l, t!("· minimizada", "· minimized")).color(l.text_tertiary()).wrapping(Wrapping::None))
                        .spacing(ui::SPACE_XS)
                        .into()
                } else {
                    one_line(ui::caption(l, who))
                };
                app_row(l, p.win_icon(w.hwnd), w.title.as_str(), second, Msg::Procs(procs::Msg::Activate(w.hwnd)), Msg::Procs(procs::Msg::Menu(w.hwnd)))
            })),
        }
        kit::panel(l, head, body)
    }

    /// Apps só na bandeja (sem janela): clique abre, botão direito abre o menu.
    fn tray_panel(&self, l: &Look) -> Element<'_, Msg> {
        let p = &self.procs;
        let head = kit::header(l, icons::APPS, t!("Bandeja", "System tray"), Self::count_meta(l, p.tray.len(), "app", "apps"), None);
        let body: Vec<Element<'_, Msg>> = match (&p.apps, p.tray.is_empty()) {
            (None, _) => kit::skeleton_rows(l, self.phase(crate::SHINE), 2, ui::ROW_H_3),
            (Some(_), true) => vec![kit::notice(l, icons::INFO, t!("Nada só na bandeja", "Nothing only in the tray"), ui::caption(l, t!("Apps perto do relógio, sem janela aberta.", "Apps near the clock, with no open window.")).into(), None)],
            (Some(_), false) => p
                .tray
                .iter()
                .map(|t| {
                    let file = t.exe.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
                    app_row(l, p.exe_icon(&t.exe), p.exe_label(&t.exe), one_line(ui::caption(l, file)), Msg::Procs(procs::Msg::TrayOpen(t.pid)), Msg::Procs(procs::Msg::TrayMenu(t.pid)))
                })
                .collect(),
        };
        kit::panel_ext(l, head, body, self.stretch)
    }

    /// Processos agrupados: cabeçalho de colunas (ordena), linhas com ícone, nome (N), barrinha, CPU,
    /// memória e segurar para encerrar.
    fn procs_panel(&self, l: &Look) -> Element<'_, Msg> {
        let p = &self.procs;
        let meta = p.shown.is_some().then(|| kit::meta(l, fmt(t!("{} processos", "{} processes"), &[&p.count])));
        let head = kit::header(l, icons::LIST, t!("Processos", "Processes"), meta, Some(self.search(l, t!("Pesquisar processos", "Search processes"))));
        let mut body: Vec<Element<'_, Msg>> = self.procs_error(l).into_iter().collect();
        let sort = |s| Msg::Procs(procs::Msg::Sort(s));
        let cols = Row::new()
            .push(Space::new().width(ui::ICON_MD))
            .push(container(ui::caption(l, t!("Nome", "Name")).color(l.text_tertiary())).width(Length::Fill))
            .push(sort_cell(l, "CPU", CPU_W, p.sort == Sort::Cpu, sort(Sort::Cpu)))
            .push(sort_cell(l, t!("Memória", "Memory"), MEM_W, p.sort == Sort::Mem, sort(Sort::Mem)))
            .push(Space::new().width(kit::ICON_BUTTON))
            .spacing(ui::PAD)
            .align_y(Alignment::Center);
        body.push(kit::line(cols, COLS_H));
        let total = self.last.map_or(0, |s| s.ram.1);
        match &p.shown {
            None => body.extend(kit::skeleton_rows(l, self.phase(crate::SHINE), 6, ui::ROW_H_2)),
            Some(v) if v.is_empty() => body.push(Self::no_match(l)),
            Some(v) => body.extend(v.iter().map(|s| self.proc_row(l, s, total))),
        }
        kit::panel_ext(l, head, body, self.stretch)
    }

    fn proc_row<'a>(&'a self, l: &Look, s: &'a Shown, ram_total: u64) -> Element<'a, Msg> {
        let p = &self.procs;
        let g = &s.g;
        let mut name = Row::new().push(ui::body(l, p.label(g)).wrapping(Wrapping::None)).spacing(ui::SPACE_XS + ui::SPACE_XXS).align_y(Alignment::Center);
        if !s.count.is_empty() {
            name = name.push(ui::caption(l, s.count.as_str()).color(l.text_tertiary()).wrapping(Wrapping::None));
        }
        // Barrinha da coluna ordenada (CPU da máquina ou fração da RAM), cor pelo nível.
        let f = match p.sort {
            Sort::Cpu => g.cpu,
            Sort::Mem => frac(g.mem, ram_total),
        };
        let fill = if f >= 0.8 { l.level(f) } else { l.accent };
        let left = Column::new().push(container(name).width(Length::Fill).clip(true)).push(kit::bar(l, f, fill)).spacing(ui::SPACE_XS).width(Length::Fill);
        let value = |t: &'a str, w: f32, strong: bool| {
            let t = ui::body(l, t);
            container(if strong { t } else { t.color(l.text_secondary()) }).width(w).align_right(w)
        };
        let cpu_txt = ui::body(l, s.cpu.as_str());
        let cpu: Element<'a, Msg> = if g.cpu >= 0.8 { container(cpu_txt.color(l.level(g.cpu))).width(CPU_W).align_right(CPU_W).into() } else { value(s.cpu.as_str(), CPU_W, p.sort == Sort::Cpu).into() };
        let mf = frac(g.mem, ram_total);
        let mem: Element<'a, Msg> = if mf >= 0.8 { container(ui::body(l, s.mem.as_str()).color(l.level(mf))).width(MEM_W).align_right(MEM_W).into() } else { value(s.mem.as_str(), MEM_W, p.sort == Sort::Mem).into() };
        let kill: Element<'a, Msg> = if s.critical {
            Space::new().width(kit::ICON_BUTTON).into()
        } else {
            let held = self.hold.as_ref().is_some_and(|h| matches!(&h.target, Target::Group(n) if *n == g.name));
            let prog = if held { self.hold.as_ref().map_or(0.0, |h| h.p) } else { 0.0 };
            hold::icon(l, icons::STOP, t!("Segure para encerrar", "Hold to end"), prog, Msg::HoldStart(Target::Group(g.name.clone())), Msg::HoldEnd)
        };
        let row = Row::new()
            .push(app_icon(l, g.exe.as_deref().and_then(|e| p.exe_icon(e)), ui::ICON_MD))
            .push(left)
            .push(cpu)
            .push(mem)
            .push(kill)
            .spacing(ui::PAD)
            .align_y(Alignment::Center);
        kit::line(row, ui::ROW_H_2)
    }
}
