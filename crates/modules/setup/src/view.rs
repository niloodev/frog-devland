//! A tela do assistente: cabeçalho fixo (título do passo + "Passo 2 de 6"), conteúdo em cartões que rola,
//! rodapé fixo ("Pular" à esquerda; "Voltar" e o primário à direita). Só tokens de `frog-devland-ui`.
use crate::plan::{DOCKER, ISLANDS, LANGS, MONITORS, TERMINAL};
use crate::{Maint, Mode, Msg, Setup, Side, Step};
use agents::Kind;
use frog_devland_i18n::{fmt, lang, t, Lang};
use frog_devland_ui::{self as ui, Look, icons, kit};
use iced::widget::{Column, Row, Space, container, toggler};
use iced::{Alignment, Element, Length, Padding};

/// Rótulo de uma opção com versões pt/en.
fn pick(pt: &'static str, en: &'static str) -> &'static str {
    if lang() == Lang::En { en } else { pt }
}

/// Linha: ícone, título e legenda à esquerda; controle à direita (padrão das listas da Dev).
fn row<'a>(l: &Look, i: icons::Icon, title: impl ToString, sub: impl ToString, control: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
    let sub = sub.to_string();
    let mut text = Column::new().push(ui::body(l, title.to_string())).spacing(ui::SPACE_XXS);
    if !sub.is_empty() {
        text = text.push(ui::caption(l, sub).color(l.text_secondary()));
    }
    let mut r = Row::new()
        .push(container(icons::icon(i, ui::ICON, l.text_secondary())).width(ui::LIST_LEAD))
        .push(container(text).width(Length::Fill))
        .spacing(ui::PAD)
        .align_y(Alignment::Center);
    if let Some(c) = control {
        r = r.push(c);
    }
    kit::line(r, ui::ROW_H_2 + ui::GAP)
}

fn switch<'a>(on: bool, m: impl Fn(bool) -> Msg + 'a) -> Element<'a, Msg> {
    toggler(on).on_toggle(m).size(20).into()
}

fn panel<'a>(l: &Look, i: icons::Icon, title: &'static str, body: Vec<Element<'a, Msg>>) -> Element<'a, Msg> {
    kit::panel(l, kit::header(l, i, title, None, None), body)
}

pub(crate) fn view<'a>(s: &'a Setup, l: &Look) -> Element<'a, Msg> {
    let steps = s.steps();
    let (title, body) = match s.current() {
        Step::Welcome => (t!("Boas-vindas ao Frog Devland", "Welcome to Frog Devland"), welcome(s, l)),
        Step::Environment => (t!("Seu ambiente", "Your environment"), environment(s, l)),
        Step::Projects => (t!("Projetos", "Projects"), projects(s, l)),
        Step::Agents => (t!("Agentes de IA", "AI agents"), agents_step(s, l)),
        Step::Islands => (t!("Ilhas", "Islands"), islands(s, l)),
        Step::Summary => (t!("Resumo", "Summary"), summary(s, l)),
        Step::Maintenance => (t!("Manutenção", "Maintenance"), maintenance(s, l)),
    };
    let head = Column::new()
        .push(ui::subtitle(l, title))
        .push(ui::caption(l, fmt(t!("Passo {} de {}", "Step {} of {}"), &[&(s.step + 1), &steps.len()])).color(l.text_tertiary()))
        .spacing(ui::SPACE_XXS)
        .padding(Padding { top: ui::PAD * 2.0, bottom: ui::PAD, left: ui::PAD * 2.0, right: ui::PAD * 2.0 });
    let content = kit::scroll(l, Column::with_children(body).spacing(ui::GAP).padding(Padding { top: 0.0, bottom: ui::PAD, left: ui::PAD * 2.0, right: ui::PAD * 2.0 }));
    Column::new().push(head).push(container(content).height(Length::Fill)).push(footer(s, l)).into()
}

fn footer<'a>(s: &'a Setup, l: &Look) -> Element<'a, Msg> {
    let last = s.step + 1 >= s.steps().len();
    let primary = match s.current() {
        Step::Summary if !s.applied => t!("Aplicar", "Apply"),
        _ if last => t!("Concluir", "Finish"),
        _ => t!("Próximo", "Next"),
    };
    let next_icon = if primary == t!("Próximo", "Next") { icons::ARROW_RIGHT } else { icons::CHECK };
    let mut r = Row::new().spacing(ui::GAP).align_y(Alignment::Center);
    let skip = if s.mode == Mode::First { t!("Pular configuração", "Skip setup") } else { t!("Fechar sem gravar", "Close without saving") };
    if !s.applied {
        r = r.push(kit::link(l, icons::CLOSE, skip, ui::CONTROL_H, Msg::Skip));
    }
    r = r.push(Space::new().width(Length::Fill));
    if s.step > 0 && !s.busy {
        r = r.push(kit::action(l, icons::ARROW_LEFT, t!("Voltar", "Back"), Some(Msg::Back), false).width(kit::BUTTON_W));
    }
    let ready = s.env.is_some() && !s.busy;
    r = r.push(kit::action(l, next_icon, primary, ready.then_some(Msg::Next), true).width(kit::BUTTON_WIDE_W));
    container(r).padding([ui::PAD, ui::PAD * 2.0]).width(Length::Fill).into()
}

fn welcome<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let intro = t!(
        "Ilhas no desktop com o que importa para quem desenvolve: sistema, WSL, Docker, projetos, tarefas e seus agentes de IA. Nada é gravado antes do Resumo.",
        "Desktop islands with what matters to developers: system, WSL, Docker, projects, tasks and your AI agents. Nothing is saved before the Summary."
    );
    let sel = LANGS.iter().position(|x| x.0 == s.d.language).unwrap_or(0);
    let labels = [t!("Do Windows", "From Windows"), LANGS[1].1, LANGS[2].1];
    vec![
        container(ui::body(l, intro).color(l.text_secondary())).padding([0.0, ui::SPACE_XS]).into(),
        panel(l, icons::GLOBE, t!("Idioma", "Language"), vec![seg(kit::segmented(l, &labels, sel, Msg::Lang))]),
        panel(
            l,
            icons::REFRESH,
            t!("Atualizações", "Updates"),
            vec![row(l, icons::REFRESH, t!("Avisar quando sair versão nova", "Tell me when a new version is out"), t!("Uma consulta ao GitHub quando o app abre; nada é enviado", "One check against GitHub when the app opens; nothing is sent"), Some(switch(s.d.updates, Msg::Updates)))],
        ),
    ]
}

fn environment<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let Some(env) = &s.env else { return vec![kit::panel(l, kit::header(l, icons::SEARCH, t!("Procurando o que existe nesta máquina…", "Looking at this machine…"), None, None), kit::skeleton_rows(l, 0.0, 3, ui::ROW_H_2))] };
    let mut wsl = Vec::new();
    if env.has_wsl() {
        let names: Vec<String> = env.distros.iter().map(|d| d.name.clone()).collect();
        let sub = fmt(t!("{} distro(s) · nunca é ligado sozinho", "{} distro(s) · never started on its own"), &[&names.len()]);
        wsl.push(row(l, icons::TERMINAL, t!("Usar o WSL", "Use WSL"), sub, Some(switch(s.d.wsl, Msg::Wsl))));
        if s.d.wsl {
            let sel = (!s.d.distro.is_empty()).then(|| s.d.distro.clone());
            wsl.push(row(l, icons::LIST, t!("Distro", "Distro"), t!("Cartão do WSL, pastas e Docker no WSL", "WSL card, folders and Docker in WSL"), Some(kit::select(l, names, sel, 180.0, Msg::Distro))));
        }
    } else {
        wsl.push(row(l, icons::TERMINAL, t!("Sem WSL nesta máquina", "No WSL on this machine"), t!("As partes do WSL ficam escondidas", "WSL parts stay hidden"), None));
    }
    let docker_found = match (&env.docker_windows, env.has_wsl()) {
        (Some(_), _) => t!("docker.exe no Windows encontrado", "docker.exe found on Windows"),
        (None, true) => t!("Sem docker.exe no Windows; no WSL, se a distro tiver", "No docker.exe on Windows; in WSL, if the distro has it"),
        (None, false) => t!("Docker não encontrado", "Docker not found"),
    };
    let dsel = DOCKER.iter().position(|x| x.0 == s.d.docker).unwrap_or(0);
    let dlabels: Vec<&str> = DOCKER.iter().map(|x| pick(x.1, x.2)).collect();
    let tsel = TERMINAL.iter().position(|x| x.0 == s.d.terminal).unwrap_or(0);
    let tlabels: Vec<&str> = TERMINAL.iter().map(|x| pick(x.1, x.2)).collect();
    let wt = if env.wt.is_some() { t!("Windows Terminal encontrado", "Windows Terminal found") } else { t!("Sem Windows Terminal: abre no console do Windows", "No Windows Terminal: opens in the Windows console") };
    vec![
        panel(l, icons::TERMINAL, "WSL", wsl),
        panel(l, icons::PACKAGE, "Docker", vec![row(l, icons::PACKAGE, docker_found, t!("Automático usa o do Windows se houver", "Automatic prefers the Windows one"), None), seg(kit::segmented(l, &dlabels, dsel, Msg::Docker))]),
        panel(l, icons::TERMINAL, t!("Terminal", "Terminal"), vec![row(l, icons::TERMINAL, wt, "", None), seg(kit::segmented(l, &tlabels, tsel, Msg::Terminal))]),
    ]
}

fn folder<'a>(l: &Look, side: Side, title: &'static str, value: &'a str, enabled: bool) -> Element<'a, Msg> {
    let sub = if value.is_empty() { t!("Nenhuma", "None").to_owned() } else { value.to_owned() };
    let mut c = Row::new().spacing(ui::GAP).align_y(Alignment::Center);
    if !value.is_empty() {
        c = c.push(kit::tip(l, kit::icon_button(l, icons::CLOSE, l.text_secondary(), Some(Msg::Clear(side))), t!("Tirar", "Remove")));
    }
    c = c.push(kit::action(l, icons::FOLDER_OPEN, t!("Escolher", "Choose"), enabled.then_some(Msg::Pick(side)), false).width(kit::BUTTON_W + ui::PAD * 2.0));
    row(l, icons::FOLDER, title, sub, Some(c.into()))
}

fn projects<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let wsl_ok = s.d.wsl && s.env.as_ref().is_some_and(|e| e.has_wsl());
    let mut rows = vec![folder(l, Side::Windows, t!("No Windows", "On Windows"), &s.d.projects, true)];
    if wsl_ok {
        // A pasta do WSL é escolhida pelo `\\wsl.localhost`: precisa da distro ligada (o app não liga).
        rows.push(folder(l, Side::Wsl, t!("No WSL (com a distro ligada)", "In WSL (with the distro running)"), &s.d.projects_wsl, true));
    }
    let hint = t!("Uma pasta basta. Se você usa a mesma dos dois lados, escolha só uma.", "One folder is enough. If you use the same one on both sides, pick just one.");
    vec![panel(l, icons::FOLDER, t!("Pastas de projetos", "Project folders"), rows), container(ui::caption(l, hint).color(l.text_tertiary())).padding([0.0, ui::SPACE_XS]).into()]
}

fn agents_step<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let Some(env) = &s.env else { return vec![] };
    let mut out = Vec::new();
    for k in Kind::ALL {
        let exe = match k {
            Kind::Claude => env.claude.as_deref(),
            Kind::Codex => env.codex.as_deref(),
        };
        let rows = match exe {
            Some(p) if k == Kind::Claude => {
                let sub = match &s.statusline {
                    Some(claude::StatusLine::Other(cmd)) => fmt(t!("Você usa outra: \"{}\". Ligar troca (a sua fica guardada para voltar)", "You use another one: \"{}\". Turning on replaces it (yours is kept to restore)"), &[&cmd.chars().take(40).collect::<String>()]),
                    Some(claude::StatusLine::Ours) => t!("Já ligada", "Already on").to_owned(),
                    _ => t!("Mostra os limites de uso na Agent Land", "Shows usage limits in Agent Land").to_owned(),
                };
                vec![
                    row(l, icons::ROBOT, t!("Encontrado", "Found"), p.display(), None),
                    row(l, icons::SERVER, t!("Registrar o MCP do Frog Devland", "Register the Frog Devland MCP"), t!("O agente lê o sistema e mexe na Task Land", "The agent reads the system and works on Task Land"), Some(switch(s.d.mcp[k as usize], move |v| Msg::Mcp(k, v)))),
                    row(l, icons::TASKS, t!("Instalar a skill /tarefas", "Install the /tarefas skill"), k.skills_dir(std::path::Path::new("~")).display(), Some(switch(s.d.skill[k as usize], move |v| Msg::Skill(k, v)))),
                    row(l, icons::GAUGE, t!("Status line do Claude Code", "Claude Code status line"), sub, Some(switch(s.d.statusline, Msg::StatusLine))),
                ]
            }
            Some(p) => vec![
                row(l, icons::ROBOT, t!("Encontrado", "Found"), p.display(), None),
                row(l, icons::SERVER, t!("Registrar o MCP do Frog Devland", "Register the Frog Devland MCP"), t!("O agente lê o sistema e mexe na Task Land", "The agent reads the system and works on Task Land"), Some(switch(s.d.mcp[k as usize], move |v| Msg::Mcp(k, v)))),
                row(l, icons::TASKS, t!("Instalar a skill /tarefas", "Install the /tarefas skill"), k.skills_dir(std::path::Path::new("~")).display(), Some(switch(s.d.skill[k as usize], move |v| Msg::Skill(k, v)))),
            ],
            None => vec![row(l, icons::ROBOT, t!("Não encontrado", "Not found"), t!("Instale e volte aqui (Opções › Revisar configuração)", "Install it and come back (Options › Review settings)"), None)],
        };
        out.push(kit::panel(l, kit::header(l, icons::ROBOT, k.name(), None, None), rows));
    }
    let token = row(l, icons::INFO, t!("Exigir token no MCP", "Require a token on the MCP"), t!("Só os agentes registrados aqui conseguem usar", "Only the agents registered here can use it"), Some(switch(s.d.token, Msg::Token)));
    out.push(panel(l, icons::SERVER, "MCP", vec![token]));
    out
}

fn islands<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let names = [
        (t!("Dev", "Dev"), t!("Sistema, WSL, Docker, projetos, processos, limpeza", "System, WSL, Docker, projects, processes, cleanup"), icons::DEV_TOOLS),
        (t!("Task Land", "Task Land"), t!("Quadros de tarefas (também pelo MCP)", "Task boards (also through MCP)"), icons::TASKS),
        (t!("Agent Land", "Agent Land"), t!("Limites e sessões dos agentes de IA", "AI agent limits and sessions"), icons::GAUGE),
        (t!("Swamp Land", "Swamp Land"), t!("O Wooglet, um chat com o Claude Code", "Wooglet, a chat with Claude Code"), icons::ROBOT),
    ];
    let rows: Vec<Element<'a, Msg>> = names.iter().enumerate().map(|(i, (n, d, ic))| row(l, *ic, *n, *d, Some(switch(s.d.islands[i], move |v| Msg::Island(i, v))))).collect();
    let msel = MONITORS.iter().position(|x| x.0 == s.d.monitor).unwrap_or(0);
    let mlabels: Vec<&str> = MONITORS.iter().map(|x| pick(x.1, x.2)).collect();
    let note = if s.mode == Mode::Review && s.orig_islands != s.d.islands { Some(t!("Mudar as ilhas refaz o layout", "Changing islands resets the layout")) } else { None };
    let _ = ISLANDS;
    let mut v = vec![panel(l, icons::GRID, t!("Quais ilhas", "Which islands"), rows), panel(l, icons::DEVICES, t!("Monitor", "Monitor"), vec![seg(kit::segmented(l, &mlabels, msel, Msg::Monitor))])];
    if let Some(n) = note {
        v.push(container(ui::caption(l, n).color(l.caution())).padding([0.0, ui::SPACE_XS]).into());
    }
    v
}

fn summary<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    if s.busy {
        return vec![kit::panel(l, kit::header(l, icons::REFRESH, t!("Aplicando…", "Applying…"), None, None), kit::skeleton_rows(l, 0.0, 3, ui::ROW_H_2))];
    }
    if s.applied {
        return vec![report(s, l)];
    }
    let mut what = vec![row(l, icons::SETTINGS, t!("Config do Frog Devland", "Frog Devland settings"), t!("Idioma, ambiente, pastas e ilhas", "Language, environment, folders and islands"), None)];
    if let Some(env) = &s.env {
        for k in Kind::ALL {
            let found = match k {
                Kind::Claude => env.claude.is_some(),
                Kind::Codex => env.codex.is_some(),
            };
            if found && s.d.mcp[k as usize] {
                what.push(row(l, icons::SERVER, fmt(t!("MCP no {}", "MCP in {}"), &[&k.name()]), t!("Pelo próprio CLI do agente (mcp add)", "Through the agent's own CLI (mcp add)"), None));
            }
            if found && s.d.skill[k as usize] {
                what.push(row(l, icons::TASKS, fmt(t!("Skill /tarefas no {}", "/tarefas skill in {}"), &[&k.name()]), t!("Uma do mesmo nome que não é nossa nunca é trocada", "One with the same name that isn't ours is never replaced"), None));
            }
        }
    }
    vec![panel(l, icons::LIST, t!("O que vai ser gravado", "What will be saved"), what)]
}

fn report<'a>(s: &'a Setup, l: &Look) -> Element<'a, Msg> {
    let rows: Vec<Element<'a, Msg>> = s
        .report
        .iter()
        .map(|r| {
            let (i, c) = if r.ok { (icons::CHECK, l.accent) } else { (icons::WARNING, l.critical()) };
            let line = Row::new().push(container(icons::icon(i, ui::ICON, c)).width(ui::LIST_LEAD)).push(ui::body(l, r.text.as_str())).spacing(ui::PAD).align_y(Alignment::Center);
            kit::line(line, ui::ROW_H_1)
        })
        .collect();
    panel(l, icons::CHECK, t!("Pronto", "Done"), rows)
}

fn maintenance<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let act = |i, label, m| -> Element<'a, Msg> { kit::action(l, i, label, (!s.busy).then_some(Msg::Maint(m)), false).width(kit::BUTTON_W + ui::PAD * 2.0).into() };
    let rows = vec![
        row(l, icons::REFRESH, t!("Reparar integrações", "Repair integrations"), t!("Registra de novo o MCP e a skill (porta ou pasta do app mudou)", "Registers the MCP and skill again (port or app folder changed)"), Some(act(icons::REFRESH, t!("Reparar", "Repair"), Maint::Repair))),
        row(l, icons::DELETE, t!("Remover integrações", "Remove integrations"), t!("Tira o MCP dos agentes, as skills nossas e o iniciar com o Windows", "Removes the MCP from agents, our skills and start with Windows"), Some(act(icons::DELETE, t!("Remover", "Remove"), Maint::Remove))),
        row(l, icons::DOC, t!("Exportar diagnóstico", "Export diagnostics"), t!("Ambiente e log, sem nomes nem caminhos pessoais", "Environment and log, without personal names or paths"), Some(act(icons::DOC, t!("Exportar", "Export"), Maint::Diagnostics))),
    ];
    let mut v = vec![panel(l, icons::WRENCH, t!("Manutenção", "Maintenance"), rows)];
    if !s.report.is_empty() {
        v.push(report(s, l));
    }
    v
}

/// Segmentado alinhado com a coluna de texto das linhas (depois da caixa do ícone).
fn seg<'a>(e: Element<'a, Msg>) -> Element<'a, Msg> {
    kit::line(container(e).padding(Padding { left: ui::LIST_LEAD + ui::PAD, ..Padding::ZERO }), ui::ROW_H_1 + ui::GAP)
}
