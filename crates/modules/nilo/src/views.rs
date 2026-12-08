//! Abas Docker, Android e Projetos no padrão único: painéis (`kit::panel`) com cabeçalho de 32 e linhas
//! de 32/40 (caixa à esquerda de `LIST_LEAD`, texto, ações na coluna da direita); estados dentro do painel.
use crate::android::{self, Op};
use crate::docker::{self, Container, State};
use crate::general::action;
use crate::hold::{self, Target};
use crate::projects::{self, Listing, Opener, Side};
use crate::{Msg, Nilo, SHINE, SPIN};
use frog_devland_ui::icons::{self, Icon};
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::text::Wrapping;
use iced::widget::{Column, Row, Space, button, container, mouse_area};
use iced::{Alignment, Element, Length};

/// Recuo dos detalhes de um container (alinha com o texto da linha).
const DETAIL_INDENT: f32 = ui::LIST_LEAD + ui::PAD;
/// Largura reservada às ações da linha de pasta (3 botões): o hover não mexe no resto da linha.
const FOLDER_ACTIONS_W: f32 = 3.0 * kit::ICON_BUTTON;
/// Coluna dos rótulos nos detalhes.
const DETAIL_LABEL_W: f32 = 56.0;

fn refresh<'a>(l: &Look, m: Option<Msg>) -> Element<'a, Msg> {
    kit::tip(l, kit::icon_button(l, icons::REFRESH, l.text_secondary(), m), "Atualizar")
}

fn one_line<'a>(t: iced::widget::Text<'a>) -> Element<'a, Msg> {
    container(t.wrapping(Wrapping::None)).width(Length::Fill).clip(true).into()
}

/// Caixa fixa à esquerda da linha (bolinha ou ícone centrado): todo texto começa no mesmo x.
fn lead<'a>(e: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    container(e).center(ui::LIST_LEAD).into()
}

/// Título + 2ª linha (legenda, barra) de uma linha de 40.
fn two_lines<'a>(l: &Look, title: &'a str, second: Element<'a, Msg>) -> Element<'a, Msg> {
    Column::new().push(one_line(ui::body(l, title))).push(second).width(Length::Fill).into()
}

/// Linha clicável (hover sutil, sangria até a margem do painel).
fn row_button<'a>(l: &Look, content: impl Into<Element<'a, Msg>>, h: f32, m: Msg) -> iced::widget::Button<'a, Msg> {
    button(container(content).center_y(h)).on_press(m).style(kit::row_style(l)).padding([0.0, ui::ROW_PAD]).width(Length::Fill)
}

impl Nilo {
    pub(crate) fn docker_view(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let ready = self.wsl_ready();
        let meta = self.docker.count().filter(|n| ready && *n > 0).map(|n| match n {
            1 => "1 ativo".to_owned(),
            n => format!("{n} ativos"),
        })
        .map(|s| kit::meta(l, s));
        let head = kit::header(l, icons::APPS, "Containers", meta, ready.then(|| refresh(l, Some(Msg::Docker(docker::Msg::Retry)))));
        let retry = || Some(action(l, icons::REFRESH, "Tentar", Some(Msg::Docker(docker::Msg::Retry)), false).width(kit::BUTTON_W).into());
        let body: Vec<Element<'_, Msg>> = if !ready {
            vec![self.wsl_notice(l, "Ligue para ver os containers.")]
        } else {
            match &self.docker.state {
                State::Loading => kit::skeleton_rows(l, self.phase(SHINE), 3, ui::ROW_H_2),
                State::Failed(docker::Error::Missing) => vec![kit::notice(l, icons::WARNING, "Docker não encontrado", ui::caption(l, "Instale o Docker na distro.").into(), retry())],
                State::Failed(docker::Error::Down) => vec![kit::notice(l, icons::WARNING, "Docker parado", ui::caption(l, "O serviço não está rodando.").into(), retry())],
                State::Failed(docker::Error::Other(e)) => vec![kit::notice(l, icons::WARNING, "Não deu para listar", ui::caption(l, e.as_str()).into(), retry())],
                State::Ready(v) if v.is_empty() => vec![kit::notice(l, icons::INFO, "Nenhum container ativo", ui::caption(l, "Eles aparecem aqui assim que subirem.").into(), None)],
                State::Ready(v) => self.containers(l, v.as_slice()),
            }
        };
        vec![kit::panel_ext(l, head, body, self.stretch)]
    }

    /// Containers por projeto do compose (avulsos por último; a lista já vem ordenada). Subcabeçalhos só
    /// quando há mais de um grupo ou algum projeto.
    fn containers<'a>(&'a self, l: &Look, v: &'a [Container]) -> Vec<Element<'a, Msg>> {
        let grouped = v.iter().any(|c| !c.project.is_empty());
        let mut out = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let project = &v[i].project;
            let n = v[i..].iter().take_while(|c| &c.project == project).count();
            if grouped {
                out.push(self.project_header(l, project, &v[i..i + n]));
            }
            for c in &v[i..i + n] {
                out.push(self.container_row(l, c));
                if self.docker.open.as_deref() == Some(c.id.as_str()) {
                    out.push(self.container_details(l, c));
                }
            }
            i += n;
        }
        out
    }

    /// Subcabeçalho de projeto do compose com ações: ▷ subir os parados, segurar ⏹ para parar todos.
    fn project_header<'a>(&'a self, l: &Look, project: &'a str, v: &'a [Container]) -> Element<'a, Msg> {
        let up = v.iter().filter(|c| c.running()).count();
        let label = if project.is_empty() { "Sem projeto".to_owned() } else { format!("{project} · {up}/{}", v.len()) };
        // Mesmas 2 colunas da direita das linhas (ação, seta): ▷ e ⏹ caem sob os ▷/⏹ dos containers.
        let mut cols: Vec<Element<'a, Msg>> = Vec::new();
        if !project.is_empty() && up < v.len() {
            cols.push(kit::tip(l, kit::icon_button(l, icons::PLAY, l.accent, Some(Msg::Docker(docker::Msg::StartProject(project.to_owned())))), "Subir o projeto"));
        }
        if !project.is_empty() && up > 0 {
            let t = Target::Project(project.to_owned());
            let p = hold::progress(self.hold.as_ref(), &t);
            cols.push(hold::icon(l, icons::STOP, "Segure para parar o projeto", p, Msg::HoldStart(t), Msg::HoldEnd));
        }
        while cols.len() < 2 {
            cols.push(Space::new().width(kit::ICON_BUTTON).into());
        }
        let r = Row::new().push(ui::caption(l, label).color(l.text_secondary())).push(Space::new().width(Length::Fill)).extend(cols).spacing(ui::PAD).align_y(Alignment::Center);
        kit::line(r, ui::ROW_H_1)
    }

    fn container_row<'a>(&'a self, l: &Look, c: &'a Container) -> Element<'a, Msg> {
        let stopping = self.docker.stopping.iter().any(|(id, _)| *id == c.id);
        let open = self.docker.open.as_deref() == Some(c.id.as_str());
        let color = match c.state.as_str() {
            _ if stopping => l.caution(),
            "running" if c.status.contains("(unhealthy)") => l.critical(),
            "running" if c.status.contains("health: starting") => l.caution(),
            "running" => l.success(),
            "paused" | "restarting" => l.caution(),
            _ => l.text_tertiary(),
        };
        let running = c.running();
        let line2: Element<'a, Msg> = if stopping {
            kit::busy(l, "Parando…", self.phase(SPIN))
        } else if running {
            one_line(ui::caption(l, c.image.as_str()))
        } else {
            one_line(ui::caption(l, format!("Parado · {}", c.image)).color(l.text_tertiary()))
        };
        let mut r = Row::new().push(lead(ui::dot(color, ui::DOT))).push(two_lines(l, c.name.as_str(), line2)).spacing(ui::PAD).align_y(Alignment::Center);
        if !stopping && running && let Some(h) = c.ports.iter().find_map(|p| p.host) {
            r = r.push(kit::tip(l, kit::chip(l, format!(":{h}"), true, Some(Msg::Docker(docker::Msg::Port(h)))), "Abrir no navegador"));
        }
        r = r.push(if stopping {
            Element::from(Space::new().width(kit::ICON_BUTTON))
        } else if !running {
            kit::tip(l, kit::icon_button(l, icons::PLAY, l.accent, Some(Msg::Docker(docker::Msg::Act(docker::Action::Start, c.id.clone())))), "Iniciar")
        } else {
            let t = Target::Container(c.id.clone());
            let p = hold::progress(self.hold.as_ref(), &t);
            hold::icon(l, icons::STOP, "Segure para parar", p, Msg::HoldStart(t), Msg::HoldEnd)
        });
        // Expandir na última coluna (como a seta das pastas).
        r = r.push(container(icons::icon(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, ui::ICON_SM, l.text_tertiary())).center(kit::ICON_BUTTON));
        row_button(l, r, ui::ROW_H_2, Msg::Docker(docker::Msg::Toggle(c.id.clone()))).into()
    }

    fn container_details<'a>(&'a self, l: &Look, c: &'a Container) -> Element<'a, Msg> {
        let field = |k: &'static str, v: Element<'a, Msg>| -> Element<'a, Msg> {
            Row::new().push(ui::caption(l, k).color(l.text_tertiary()).width(DETAIL_LABEL_W)).push(v).spacing(ui::GAP).align_y(Alignment::Center).into()
        };
        let val = |s: &'a str| one_line(ui::caption(l, s).color(l.text_secondary()));
        let mut col = Column::new().push(field("Status", val(c.status.as_str()))).push(field("ID", val(&c.id[..12]))).push(field("Imagem", val(c.image.as_str()))).spacing(ui::SPACE_XS);
        if !c.ports.is_empty() {
            let mut chips = Row::new().spacing(ui::SPACE_XS);
            for p in &c.ports {
                chips = chips.push(match p.host {
                    Some(h) => kit::tip(l, kit::chip(l, format!(":{h} → {}/{}", p.inner, p.proto), true, Some(Msg::Docker(docker::Msg::Port(h)))), "Abrir no navegador"),
                    None => kit::chip(l, format!("{}/{}", p.inner, p.proto), false, None),
                });
            }
            col = col.push(field("Portas", chips.wrap().into()));
        }
        // Ações: logs (Windows Terminal) e reiniciar.
        let act = |i: Icon, label: &'static str, a: docker::Action| action(l, i, label, Some(Msg::Docker(docker::Msg::Act(a, c.id.clone()))), false).width(kit::BUTTON_W + 16.0);
        let mut btns = Row::new().push(act(icons::DOC, "Logs", docker::Action::Logs)).spacing(ui::GAP);
        if c.running() {
            btns = btns.push(act(icons::RESTART, "Reiniciar", docker::Action::Restart));
        }
        col = col.push(Space::new().height(ui::SPACE_XXS)).push(btns);
        container(col).padding(iced::Padding { left: ui::ROW_PAD + DETAIL_INDENT, right: ui::ROW_PAD, top: ui::SPACE_XS, bottom: ui::GAP }).into()
    }

    /// Painel Android (sub-aba Desenvolvimento › Windows): Studio no cabeçalho (estado + Abrir) e os
    /// emuladores como linhas (ligar, segurar para desligar).
    pub(crate) fn android_panel(&self, l: &Look) -> Element<'_, Msg> {
        let a = &self.android;
        let env = a.env.as_ref();
        // Android Studio: painel de uma linha (cabeçalho com estado e "Abrir").
        // Estado no mesmo formato do WSL (bolinha + estado depois do título).
        let studio_state = match (env.map(|e| e.studio_exe.is_some()), a.studio) {
            (_, true) => kit::status(l, l.success(), "Studio aberto"),
            (Some(false), _) => kit::status(l, l.caution(), "Studio não encontrado"),
            _ => kit::status(l, l.text_tertiary(), "Studio fechado"),
        };
        let open = env.is_some_and(|e| e.studio_exe.is_some()).then(|| action(l, icons::PLAY, "Abrir", Some(Msg::Android(android::Msg::Studio)), false).width(kit::BUTTON_W).into());
        // Título "Android"; o Studio vai no estado e no botão do cabeçalho.
        let head = kit::header(l, icons::DEV_TOOLS, "Android", Some(studio_state), open);
        let on = a.on();
        let sub = if on == 0 { "Emuladores".to_owned() } else { format!("Emuladores · {on} ligado{}", if on == 1 { "" } else { "s" }) };
        let sub_row = Row::new().push(ui::caption(l, sub).color(l.text_tertiary())).push(Space::new().width(Length::Fill)).push(refresh(l, Some(Msg::Android(android::Msg::Refresh)))).align_y(Alignment::Center);
        let mut body: Vec<Element<'_, Msg>> = vec![kit::line(sub_row, ui::METRIC_H)];
        body.extend(match env {
            None => kit::skeleton_rows(l, self.phase(SHINE), 2, ui::ROW_H_2),
            Some(e) if !e.sdk => vec![kit::notice(l, icons::WARNING, "Android SDK não encontrado", ui::caption(l, "Defina nilo.android_sdk na config.").into(), None)],
            Some(android::Env { avds: Err(err), .. }) => vec![kit::notice(l, icons::WARNING, "Não deu para ler os emuladores", ui::caption(l, err.as_str()).into(), None)],
            Some(android::Env { avds: Ok(v), .. }) if v.is_empty() && a.running.is_empty() => {
                vec![kit::notice(l, icons::INFO, "Nenhum emulador", ui::caption(l, "Crie um no Device Manager do Studio.").into(), None)]
            }
            Some(android::Env { avds: Ok(v), .. }) => {
                let mut rows: Vec<Element<'_, Msg>> = v.iter().map(|avd| self.emulator_row(l, avd.name.as_str(), avd.display.as_str(), avd.api.map(|n| format!("API {n}")))).collect();
                // Rodando sem AVD conhecido (pasta de AVDs diferente, nome não lido).
                for r in a.running.iter().filter(|r| !v.iter().any(|x| x.name == r.name)) {
                    let name = if r.name.is_empty() { r.serial.as_deref().unwrap_or("Emulador") } else { r.name.as_str() };
                    rows.push(self.emulator_row(l, name, name, r.serial.clone()));
                }
                rows
            }
        });
        kit::panel(l, head, body)
    }

    fn emulator_row<'a>(&'a self, l: &Look, name: &'a str, display: &'a str, detail: Option<String>) -> Element<'a, Msg> {
        let a = &self.android;
        let running = a.running.iter().find(|r| r.name == name || r.serial.as_deref() == Some(name));
        let busy = match (a.op(name), running) {
            (Some(Op::Stopping), _) => Some("Desligando…"),
            (Some(Op::Starting), _) | (None, Some(android::Running { booted: false, .. })) => Some("Iniciando…"),
            _ => None,
        };
        let on = busy.is_none() && running.is_some();
        let line2: Element<'a, Msg> = match (busy, on) {
            (Some(b), _) => kit::busy(l, b, self.phase(SPIN)),
            (None, true) => ui::caption(l, match detail {
                Some(d) => format!("Ligado · {d}"),
                None => "Ligado".to_owned(),
            })
            .into(),
            (None, false) => ui::caption(l, detail.map_or_else(|| "Parado".to_owned(), |d| format!("Parado · {d}"))).into(),
        };
        let act: Element<'a, Msg> = match (busy, running.and_then(|r| r.serial.clone())) {
            (None, Some(serial)) if on => {
                let t = Target::Emulator(serial);
                let p = hold::progress(self.hold.as_ref(), &t);
                hold::icon(l, icons::POWER, "Segure para desligar", p, Msg::HoldStart(t), Msg::HoldEnd)
            }
            (None, _) if !on => kit::tip(l, kit::icon_button(l, icons::PLAY, l.accent, Some(Msg::Android(android::Msg::Start(name.to_owned())))), "Ligar"),
            _ => Space::new().width(kit::ICON_BUTTON).into(),
        };
        // Bolinha de estado (como nos containers): o ícone de celular fica só no trilho.
        let color = if busy.is_some() { l.caution() } else if on { l.success() } else { l.text_tertiary() };
        let icon = lead(ui::dot(color, ui::DOT));
        kit::line(Row::new().push(icon).push(two_lines(l, display, line2)).push(act).spacing(ui::PAD).align_y(Alignment::Center), ui::ROW_H_2)
    }

    pub(crate) fn projects_view(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let p = &self.projects;
        let (win, wsl) = (projects::has(&self.cfg, Side::Windows), projects::has(&self.cfg, Side::Wsl));
        if !win && !wsl {
            let head = kit::header(l, icons::LIBRARY, "Projetos", None, None);
            return vec![kit::panel_ext(l, head, vec![kit::notice(l, icons::WARNING, "Nenhuma pasta configurada", ui::caption(l, "Defina nilo.projects na config.").into(), None)], self.stretch)];
        }
        let usable = p.side == Side::Windows || self.wsl_ready();
        let pm = |m: projects::Msg| Msg::Projects(m);
        // Cabeçalho: lado (segmentado) e atualizar.
        let side: Element<'_, Msg> = if win && wsl {
            let sel = usize::from(p.side == Side::Wsl);
            kit::segmented(l, &["Windows", "WSL"], sel, move |i| pm(projects::Msg::Side(if i == 0 { Side::Windows } else { Side::Wsl })))
        } else {
            ui::strong(l, if win { "Windows" } else { "WSL" }).into()
        };
        let head_row = Row::new()
            .push(container(icons::icon(icons::LIBRARY, ui::ICON, l.text_secondary())).center(ui::LIST_LEAD))
            .push(side)
            .push(Space::new().width(Length::Fill))
            .push(refresh(l, usable.then_some(pm(projects::Msg::Refresh))))
            .spacing(ui::PAD)
            .align_y(Alignment::Center);
        let mut body: Vec<Element<'_, Msg>> = Vec::new();
        if !usable {
            body.push(self.wsl_notice(l, "Ligue para ver as pastas da distro."));
        } else {
            body.push(self.breadcrumb(l));
            body.push(kit::divider(l));
            match &p.list {
                Listing::Idle | Listing::Loading => body.extend(kit::skeleton_rows(l, self.phase(SHINE), 4, ui::ROW_H_1)),
                Listing::Failed(e) => {
                    let back = (!p.segs().is_empty()).then(|| action(l, icons::HOME, "Início", Some(pm(projects::Msg::Crumb(0))), false).width(kit::BUTTON_W).into());
                    body.push(kit::notice(l, icons::WARNING, "Não deu para abrir a pasta", ui::caption(l, e.as_str()).into(), back));
                }
                Listing::Ready(v) if v.is_empty() => body.push(kit::notice(l, icons::INFO, "Pasta vazia", ui::caption(l, "Nenhuma subpasta aqui.").into(), None)),
                Listing::Ready(v) => body.extend(v.iter().enumerate().map(|(i, e)| self.folder_row(l, i, e))),
            }
        }
        let main = kit::panel_ext(l, kit::line(head_row, ui::HEADER_H), body, self.stretch);
        match self.recent_panel(l) {
            Some(r) => vec![r, main],
            None => vec![main],
        }
    }

    /// Recentes (as últimas 5 pastas abertas): nome, lado e caminho, com as 3 ações sempre à vista.
    fn recent_panel(&self, l: &Look) -> Option<Element<'_, Msg>> {
        let p = &self.projects;
        if p.recent.is_empty() {
            return None;
        }
        let pm = |m: projects::Msg| Msg::Projects(m);
        let rows = p
            .recent
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let name = r.segs.last().map_or("", String::as_str);
                let side = if r.side == Side::Windows { "Windows" } else { "WSL" };
                let parent = r.segs[..r.segs.len().saturating_sub(1)].join(" › ");
                let sub = if parent.is_empty() { side.to_owned() } else { format!("{side} · {parent}") };
                let usable = r.side == Side::Windows || self.wsl_ready();
                let btn = |i2: Icon, tip: &'static str, o: Opener| kit::tip(l, kit::icon_button(l, i2, l.text_secondary(), usable.then_some(pm(projects::Msg::OpenRecent(o, i)))), tip);
                let row = Row::new()
                    .push(lead(icons::icon(icons::FOLDER, ui::ICON, l.text_secondary())))
                    .push(two_lines(l, name, one_line(ui::caption(l, sub))))
                    .push(btn(icons::CODE, "VS Code", Opener::Code))
                    .push(btn(icons::TERMINAL, "Terminal", Opener::Terminal))
                    .push(btn(icons::FOLDER_OPEN, "Explorer", Opener::Explorer))
                    .spacing(ui::PAD)
                    .align_y(Alignment::Center);
                kit::line(row, ui::ROW_H_2)
            })
            .collect();
        Some(kit::panel(l, kit::header(l, icons::HISTORY, "Recentes", None, None), rows))
    }

    /// Trilha (32): voltar, raiz › … › atual, e ações da pasta atual na coluna da direita.
    fn breadcrumb(&self, l: &Look) -> Element<'_, Msg> {
        let p = &self.projects;
        let segs = p.segs();
        let pm = |m: projects::Msg| Msg::Projects(m);
        let root = match p.side {
            Side::Windows => std::path::Path::new(&self.cfg.projects).file_name().and_then(|s| s.to_str()).unwrap_or("projetos"),
            Side::Wsl => self.cfg.projects_wsl.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("/"),
        };
        let back = (!segs.is_empty()).then(|| pm(projects::Msg::Crumb(segs.len() - 1)));
        let mut row = Row::new().push(kit::tip(l, kit::icon_button(l, icons::BACK, l.text_secondary(), back), "Voltar")).spacing(ui::SPACE_XXS).align_y(Alignment::Center);
        // Nível k (0 = raiz); mostra a raiz e os 2 últimos, com "…" no meio.
        let names: Vec<&str> = std::iter::once(root).chain(segs.iter().map(String::as_str)).collect();
        let last = names.len() - 1;
        let crumb_style = {
            let (sec, txt) = (l.text_secondary(), l.text());
            move |_: &iced::Theme, st: iced::widget::button::Status| iced::widget::button::Style {
                text_color: if matches!(st, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed) { txt } else { sec },
                ..Default::default()
            }
        };
        for (k, name) in names.iter().enumerate() {
            if k > 0 && k + 2 < last {
                if k == 1 {
                    row = row.push(chevron(l)).push(ui::caption(l, "…"));
                }
                continue;
            }
            if k > 0 {
                row = row.push(chevron(l));
            }
            row = row.push(if k == last {
                Element::from(container(ui::strong(l, *name).wrapping(Wrapping::None)).padding([0.0, ui::SPACE_XS]))
            } else {
                let t = iced::widget::text(*name).size(ui::BODY.0).line_height(iced::widget::text::LineHeight::Absolute(ui::BODY.1.into())).font(ui::FONT).wrapping(Wrapping::None);
                button(t).padding([ui::SPACE_XXS, ui::SPACE_XS]).on_press(pm(projects::Msg::Crumb(k))).style(crumb_style).into()
            });
        }
        let actions = Row::new()
            .push(open_button(l, icons::CODE, "VS Code", pm(projects::Msg::Open(Opener::Code, None))))
            .push(open_button(l, icons::TERMINAL, "Terminal", pm(projects::Msg::Open(Opener::Terminal, None))))
            .push(open_button(l, icons::FOLDER_OPEN, "Explorer", pm(projects::Msg::Open(Opener::Explorer, None))));
        // Recuo esquerdo menor: o ícone de "voltar" (centrado em 28) cai no mesmo x dos ícones das linhas.
        let left = ui::ROW_PAD - (kit::ICON_BUTTON - ui::LIST_LEAD) / 2.0;
        container(Row::new().push(container(row).width(Length::Fill).clip(true)).push(actions).align_y(Alignment::Center))
            .width(Length::Fill)
            .center_y(ui::ROW_H_1)
            .padding(iced::Padding { left, right: ui::ROW_PAD, ..iced::Padding::ZERO })
            .into()
    }

    fn folder_row<'a>(&'a self, l: &Look, i: usize, e: &'a projects::Entry) -> Element<'a, Msg> {
        let pm = |m: projects::Msg| Msg::Projects(m);
        let hovered = self.projects.hover == Some(i);
        let mut r = Row::new()
            .push(lead(icons::icon(icons::FOLDER, ui::ICON, if e.branch.is_some() { l.accent } else { l.text_secondary() })))
            .push(one_line(ui::body(l, e.name.as_str())))
            .spacing(ui::PAD)
            .align_y(Alignment::Center);
        if let Some(b) = &e.branch {
            // Branch atual (do `.git/HEAD`).
            r = r.push(kit::tip(l, kit::chip(l, b.as_str(), false, None), "Branch"));
        }
        // Espaço fixo à direita: ações no hover, seta fora dele (nada se mexe).
        let trailing: Element<'a, Msg> = if hovered {
            Row::new()
                .push(open_button(l, icons::CODE, "VS Code", pm(projects::Msg::Open(Opener::Code, Some(i)))))
                .push(open_button(l, icons::TERMINAL, "Terminal", pm(projects::Msg::Open(Opener::Terminal, Some(i)))))
                .push(open_button(l, icons::FOLDER_OPEN, "Explorer", pm(projects::Msg::Open(Opener::Explorer, Some(i)))))
                .into()
        } else {
            container(container(icons::icon(icons::CHEVRON_RIGHT, ui::ICON_SM, l.text_tertiary())).center(kit::ICON_BUTTON)).align_right(FOLDER_ACTIONS_W).into()
        };
        r = r.push(container(trailing).width(FOLDER_ACTIONS_W));
        mouse_area(row_button(l, r, ui::ROW_H_1, pm(projects::Msg::Enter(i)))).on_enter(pm(projects::Msg::Hover(i))).on_exit(pm(projects::Msg::Unhover(i))).into()
    }
}

fn chevron<'a>(l: &Look) -> Element<'a, Msg> {
    icons::icon(icons::CHEVRON_RIGHT, ui::ICON_SM, l.text_tertiary()).into()
}

fn open_button<'a>(l: &Look, i: Icon, tip: &'a str, m: Msg) -> Element<'a, Msg> {
    kit::tip(l, kit::icon_button(l, i, l.text_secondary(), Some(m)), tip)
}
