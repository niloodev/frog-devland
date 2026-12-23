//! A tela do assistente: cabeçalho fixo (título do passo + "Passo 2 de 6"), conteúdo em cartões que rola,
//! rodapé fixo ("Pular" à esquerda; "Voltar" e o primário à direita). Só tokens de `frog-devland-ui`.
use crate::plan::{DOCKER, ISLANDS, LANGS, MONITORS, TERMINAL, WslState};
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

/// Linha: ícone, título e legenda à esquerda; controle à direita (padrão das listas da Dev). Altura mínima
/// de 2 linhas; legenda longa (caminho, outro idioma) quebra e a linha cresce, sem passar por cima da de baixo.
fn row<'a>(l: &Look, i: icons::Icon, title: impl ToString, sub: impl ToString, control: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
    let sub = sub.to_string();
    let mut text = Column::new().push(ui::body(l, title.to_string())).spacing(ui::SPACE_XXS);
    if !sub.is_empty() {
        text = text.push(ui::caption(l, sub).color(l.text_secondary()));
    }
    let mut r = Row::new()
        .push(Space::new().width(0.0).height(ui::ROW_H_2 + ui::GAP))
        .push(container(icons::icon(i, ui::ICON, l.text_secondary())).width(ui::LIST_LEAD))
        .push(container(text).width(Length::Fill).padding([ui::SPACE_XS, 0.0]))
        .spacing(ui::PAD)
        .align_y(Alignment::Center);
    if let Some(c) = control {
        r = r.push(c);
    }
    container(r).width(Length::Fill).padding([0.0, ui::ROW_PAD]).into()
}

/// Corta `s` em `n` caracteres, com "…" se cortou.
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_owned() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

/// Largura dos botões da Manutenção (cabe "Segure para remover" e "Hold to remove").
const MAINT_W: f32 = kit::BUTTON_WIDE_W + ui::PAD * 4.0;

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
        .push(ui::caption(l, fmt(t!("Passo {} de {}", "Step {} of {}"), &[&(s.step + 1), &steps.len()])).color(l.text_secondary()))
        .spacing(ui::SPACE_XXS)
        .padding(Padding { top: ui::PAD * 2.0, bottom: ui::PAD, left: ui::PAD * 2.0, right: ui::PAD * 2.0 });
    let content = kit::scroll(l, Column::with_children(body).spacing(ui::GAP).padding(Padding { top: 0.0, bottom: ui::PAD, left: ui::PAD * 2.0, right: ui::PAD * 2.0 }));
    Column::new().push(head).push(container(content).height(Length::Fill)).push(footer(s, l)).into()
}

fn footer<'a>(s: &'a Setup, l: &Look) -> Element<'a, Msg> {
    let last = s.step + 1 >= s.steps().len();
    let primary = match s.current() {
        Step::Summary if !s.applied && s.needs_apply() => t!("Aplicar", "Apply"),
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
    let ready = s.env.is_some() && !s.busy && !(s.current() == Step::Summary && s.reading_wsl());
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
        container(ui::body(l, intro).color(l.text_secondary())).padding([0.0, 0.0]).into(),
        panel(l, icons::GLOBE, t!("Idioma", "Language"), vec![seg(kit::segmented(l, &labels, sel, Msg::Lang))]),
        panel(
            l,
            icons::REFRESH,
            t!("Versões novas", "New versions"),
            {
                use frog_devland_config::UpdateMode as U;
                let sel = U::ALL.iter().position(|m| *m == s.d.updates).unwrap_or(0);
                let labels = [t!("Desligado", "Off"), t!("Avisar", "Notify"), t!("Automático", "Automatic")];
                // O que cada escolha faz, antes de escolher: só a legenda da atual aparece.
                let sub = match s.d.updates {
                    U::Off => t!("O app não procura versões novas", "The app doesn't look for new versions"),
                    U::Notify => t!("Consulta o GitHub ao abrir e avisa; nada é baixado sem você pedir", "Checks GitHub when the app opens and tells you; nothing is downloaded unless you ask"),
                    U::Auto => t!("Baixa do GitHub, confere a assinatura e pede para reiniciar; se você não clicar, a troca é na próxima abertura", "Downloads from GitHub, checks the signature and asks to restart; if you don't click, it switches next time the app opens"),
                };
                // Cresce com o texto (a do Automático quebra na janela mínima).
                let note = container(ui::caption(l, sub)).padding(Padding { left: ui::LIST_LEAD + ui::PAD + ui::ROW_PAD, right: ui::ROW_PAD, bottom: ui::GAP, top: 0.0 }).into();
                vec![seg(kit::segmented(l, &labels, sel, Msg::Updates)), note]
            },
        ),
    ]
}

fn environment<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let Some(env) = &s.env else { return vec![kit::panel(l, kit::header(l, icons::SEARCH, t!("Procurando o que existe nesta máquina…", "Looking at this machine…"), None, None), kit::skeleton_rows(l, 0.0, 3, ui::ROW_H_2))] };
    let mut wsl = Vec::new();
    if env.has_wsl() {
        let names: Vec<String> = env.distros.iter().map(|d| d.name.clone()).collect();
        let sub = if names.len() == 1 { t!("1 distro · nunca é ligado sozinho", "1 distro · never started on its own").to_owned() } else { fmt(t!("{} distros · nunca é ligado sozinho", "{} distros · never started on its own"), &[&names.len()]) };
        wsl.push(row(l, icons::TERMINAL, t!("Usar o WSL", "Use WSL"), sub, Some(switch(s.d.wsl, Msg::Wsl))));
        if s.d.wsl {
            let sel = (!s.d.distro.is_empty()).then(|| s.d.distro.clone());
            wsl.push(row(l, icons::LIST, t!("Distro", "Distro"), t!("Cartão do WSL, pastas e Docker no WSL", "WSL card, folders and Docker in WSL"), Some(kit::select(l, names, sel, 180.0, Msg::Distro))));
        }
    } else {
        wsl.push(row(l, icons::TERMINAL, t!("Sem WSL nesta máquina", "No WSL on this machine"), t!("As partes do WSL ficam escondidas", "WSL parts stay hidden"), None));
    }
    let wsl_on = env.has_wsl() && s.d.wsl;
    let docker_found = match (&env.containers, wsl_on) {
        (Some((e, _)), _) => fmt(t!("{} no Windows encontrado", "{} found on Windows"), &[&e.name()]),
        (None, true) => t!("Sem Docker no Windows; no WSL, se a distro tiver", "No Docker on Windows; in WSL, if the distro has it").to_owned(),
        (None, false) => t!("Docker não encontrado", "Docker not found").to_owned(),
    };
    let docker_auto = match &env.containers {
        // O Podman e o nerdctl não passam na frente do Docker da distro.
        Some((e, _)) if *e != frog_devland_env::Engine::Docker && wsl_on => fmt(t!("Automático usa o Docker do WSL; para o {}, escolha Windows", "Automatic uses Docker in WSL; for {}, choose Windows"), &[&e.name()]),
        _ if !wsl_on => t!("Automático usa o do Windows, se houver", "Automatic uses the Windows one, if there is one").to_owned(),
        _ => t!("Automático usa o do Windows se houver; senão, o do WSL", "Automatic prefers the Windows one; otherwise the WSL one").to_owned(),
    };
    // Só as escolhas que valem nesta máquina (sem WSL não há "WSL"; sem motor no Windows, sem "Windows"; sem WT,
    // sem "Windows Terminal"). A escolhida aparece mesmo assim, para não sumir de baixo da pessoa.
    let dvalid = |v: &str| match v {
        "windows" => env.containers.is_some(),
        "wsl" => wsl_on,
        _ => true,
    };
    let didx: Vec<usize> = (0..DOCKER.len()).filter(|&i| dvalid(DOCKER[i].0) || DOCKER[i].0 == s.d.docker).collect();
    let dsel = didx.iter().position(|&i| DOCKER[i].0 == s.d.docker).unwrap_or(0);
    let dlabels: Vec<&str> = didx.iter().map(|&i| pick(DOCKER[i].1, DOCKER[i].2)).collect();
    let tidx: Vec<usize> = (0..TERMINAL.len()).filter(|&i| TERMINAL[i].0 != "wt" || env.wt.is_some() || TERMINAL[i].0 == s.d.terminal).collect();
    let tsel = tidx.iter().position(|&i| TERMINAL[i].0 == s.d.terminal).unwrap_or(0);
    let tlabels: Vec<&str> = tidx.iter().map(|&i| pick(TERMINAL[i].1, TERMINAL[i].2)).collect();
    let wt = if env.wt.is_some() { t!("Windows Terminal encontrado", "Windows Terminal found") } else { t!("Sem Windows Terminal: abre no console do Windows", "No Windows Terminal: opens in the Windows console") };
    vec![
        panel(l, icons::TERMINAL, "WSL", wsl),
        panel(l, icons::PACKAGE, "Docker", vec![row(l, if env.containers.is_some() { icons::CHECK } else { icons::INFO }, docker_found, docker_auto, None), seg(kit::segmented(l, &dlabels, dsel, move |j| Msg::Docker(didx[j])))]),
        panel(l, icons::TERMINAL, t!("Terminal", "Terminal"), vec![row(l, if env.wt.is_some() { icons::CHECK } else { icons::INFO }, wt, "", None), seg(kit::segmented(l, &tlabels, tsel, move |j| Msg::Terminal(tidx[j])))]),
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
    if s.distro_off {
        let off = t!("Ligue o WSL e escolha de novo (o Frog Devland não liga o WSL sozinho).", "Start WSL and choose again (Frog Devland never starts WSL on its own).");
        rows.push(kit::notice(l, icons::WARNING, t!("A distro está desligada", "The distro is off"), ui::caption(l, off).color(l.caution()).into(), None));
    }
    let hint = t!("Uma pasta basta. Se você usa a mesma dos dois lados, escolha só uma.", "One folder is enough. If you use the same one on both sides, pick just one.");
    vec![panel(l, icons::FOLDER, t!("Pastas de projetos", "Project folders"), rows), ui::caption(l, hint).color(l.text_secondary()).into()]
}

fn agents_step<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    let Some(env) = &s.env else { return vec![] };
    // Vale para todos: antes dos agentes.
    let token = row(l, icons::LOCK, t!("Exigir token no MCP", "Require a token on the MCP"), t!("É como os agentes falam com o app. Com token, só os registrados aqui conseguem", "It's how agents talk to the app. With a token, only the ones registered here can"), Some(switch(s.d.token, Msg::Token)));
    let mut out = vec![panel(l, icons::SERVER, "MCP", vec![token])];
    let (mut any, mut missing) = (false, Vec::new());
    for k in Kind::ALL {
        let (exe, rows) = match k.exe(env) {
            Some(p) => {
                // A pasta de skills de vários: diz com quem é dividida (o interruptor muda junto).
                let dir = |k: Kind| k.skills_dir(std::path::Path::new("~"));
                let with: Vec<&str> = Kind::ALL.into_iter().filter(|x| *x != k && x.exe(env).is_some() && dir(*x) == dir(k)).map(Kind::name).collect();
                let place = if with.is_empty() { dir(k).display().to_string() } else { fmt(t!("{} · vale também para {}", "{} · also applies to {}"), &[&dir(k).display(), &crate::plan::names(&with)]) };
                let mut rows = vec![
                    row(l, icons::SERVER, t!("Registrar o MCP do Frog Devland", "Register the Frog Devland MCP"), t!("O agente lê o sistema e mexe na Task Land", "The agent reads the system and works on Task Land"), Some(switch(s.d.mcp[k as usize], move |v| Msg::Mcp(k, v)))),
                    row(l, icons::TASKS, t!("Instalar a skill /tarefas", "Install the /tarefas skill"), place, Some(switch(s.d.skill[k as usize], move |v| Msg::Skill(k, v)))),
                ];
                // A status line é só do Claude Code.
                if k == Kind::Claude {
                    let sub = match &s.statusline {
                        Some(claude::StatusLine::Other(cmd)) => fmt(t!("Você usa outra: \"{}\". Ligar troca (a sua fica guardada para voltar)", "You use another one: \"{}\". Turning on replaces it (yours is kept to restore)"), &[&short(cmd, 40)]),
                        Some(claude::StatusLine::Ours) => t!("Já ligada", "Already on").to_owned(),
                        _ => t!("Mostra os limites de uso na Agent Land", "Shows usage limits in Agent Land").to_owned(),
                    };
                    rows.push(row(l, icons::GAUGE, t!("Status line do Claude Code", "Claude Code status line"), sub, Some(switch(s.d.statusline, Msg::StatusLine))));
                }
                (p, rows)
            }
            None => {
                missing.push(k.name());
                continue;
            }
        };
        any = true;
        // Onde está o programa: na dica.
        let found = kit::tip(l, kit::status(l, l.accent, t!("Encontrado", "Found")), exe.to_str().unwrap_or_default());
        out.push(kit::panel(l, kit::header(l, icons::ROBOT, k.name(), Some(found), None), rows));
    }
    if !missing.is_empty() {
        let title = if !any { t!("Nenhum agente encontrado", "No agent found") } else { t!("Não encontrados", "Not found") };
        let sub = fmt(t!("{}. Instale e volte aqui (Opções › Configuração › Revisar)", "{}. Install and come back (Options › Setup › Review)"), &[&missing.join(", ")]);
        let head = if !any { t!("Agentes de IA", "AI agents") } else { t!("Outros agentes", "Other agents") };
        out.push(panel(l, icons::ROBOT, head, vec![row(l, icons::INFO, title, sub, None)]));
    }
    if s.d.wsl && !s.d.distro.is_empty() {
        out.push(wsl_agents(s, l));
    }
    out
}

/// Os agentes de dentro da distro: a ponte do MCP (stdio), um interruptor por agente encontrado.
fn wsl_agents<'a>(s: &'a Setup, l: &Look) -> Element<'a, Msg> {
    let retry = || Some(kit::action(l, icons::REFRESH, t!("Tentar de novo", "Try again"), Some(Msg::WslRetry), false).width(kit::BUTTON_WIDE_W).into());
    let warn = |title, sub: String| vec![kit::notice(l, icons::WARNING, title, ui::caption(l, sub).color(l.caution()).into(), retry())];
    let mut meta = s.d.distro.clone();
    let rows = match s.wsl_agents.as_ref().map(|w| &w.state) {
        None => {
            meta.push_str(t!(" · procurando…", " · searching…"));
            kit::skeleton_rows(l, 0.0, 2, ui::ROW_H_2 + ui::GAP)
        }
        Some(WslState::Off) => warn(t!("A distro está desligada", "The distro is off"), t!("Ligue o WSL e tente de novo (o Frog Devland não liga o WSL sozinho).", "Start WSL and try again (Frog Devland never starts WSL on its own).").into()),
        Some(WslState::Failed(e)) => warn(t!("Não deu para ler a distro", "Couldn't read the distro"), e.clone()),
        Some(WslState::Ready { found, .. }) if *found == [false; 2] => {
            vec![row(l, icons::INFO, t!("Nenhum agente na distro", "No agent in the distro"), t!("Instale o Claude Code ou o Codex nela e tente de novo", "Install Claude Code or Codex in it and try again"), retry())]
        }
        Some(WslState::Ready { found, registered, taken }) => Kind::WSL
            .into_iter()
            .filter(|k| found[*k as usize])
            .map(|k| {
                let i = k as usize;
                if registered[i] {
                    return row(l, icons::CHECK, fmt(t!("MCP já registrado no {}", "MCP already registered in {}"), &[&k.name()]), t!("Para tirar: Manutenção › Remover integrações", "To remove it: Maintenance › Remove integrations"), None);
                }
                if taken[i] {
                    return row(l, icons::INFO, fmt(t!("O {} já tem um servidor com o nosso nome", "{} already has a server with our name"), &[&k.name()]), t!("Não é a ponte: fica como está", "It isn't the bridge: left as it is"), None);
                }
                let on = Some(switch(s.d.mcp_wsl[i], move |v| Msg::McpWsl(k, v)));
                row(l, icons::SERVER, fmt(t!("Registrar o MCP no {}", "Register the MCP in {}"), &[&k.name()]), t!("O agente lê o sistema e mexe na Task Land", "The agent reads the system and works on Task Land"), on)
            })
            .collect(),
    };
    kit::panel(l, kit::header(l, icons::TERMINAL, t!("Dentro do WSL", "Inside WSL"), Some(ui::caption(l, meta).color(l.text_secondary()).into()), None), rows)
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
    let mut v = vec![panel(l, icons::GRID, t!("Quais ilhas", "Which islands"), rows), panel(l, icons::DEVICES, t!("Onde as ilhas aparecem", "Where the islands show up"), vec![seg(kit::segmented(l, &mlabels, msel, Msg::Monitor))])];
    if let Some(n) = note {
        v.push(container(ui::caption(l, n).color(l.caution())).padding([0.0, 0.0]).into());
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
    if !s.needs_apply() {
        let none = row(l, icons::CHECK, t!("Nada mudou", "Nothing changed"), t!("Nada é gravado. Siga para a Manutenção ou feche.", "Nothing is saved. Go on to Maintenance or close."), None);
        return vec![panel(l, icons::LIST, t!("O que vai ser gravado", "What will be saved"), vec![none])];
    }
    // Cada item diz onde grava: fora da pasta do app, só o que a pessoa marcou, com cópia do original.
    let mut what = vec![row(l, icons::SETTINGS, t!("Config do Frog Devland", "Frog Devland settings"), t!("Idioma, versões novas, ambiente, pastas e ilhas · config.toml do app", "Language, new versions, environment, folders and islands · the app's config.toml"), None)];
    if s.d.token {
        what.push(row(l, icons::LOCK, t!("Token do MCP", "MCP token"), t!("config.toml do app; vai junto no registro dos agentes", "the app's config.toml; sent along when registering agents"), None));
    }
    if let Some(env) = &s.env {
        for k in Kind::ALL {
            if k.exe(env).is_some() && s.d.mcp[k as usize] {
                let file = match k {
                    Kind::Claude => t!("~\\.claude.json, pelo claude mcp add (cópia guardada antes)", "~\\.claude.json, through claude mcp add (copy saved first)"),
                    Kind::Codex => t!("config.toml do Codex, pelo codex mcp add (cópia guardada antes)", "Codex's config.toml, through codex mcp add (copy saved first)"),
                    Kind::Copilot => t!("mcp-config.json do Copilot, pelo copilot mcp add (cópia guardada antes)", "Copilot's mcp-config.json, through copilot mcp add (copy saved first)"),
                    Kind::Antigravity => t!("mcp_config.json do Antigravity, pelo agy mcp add (cópia guardada antes)", "Antigravity's mcp_config.json, through agy mcp add (copy saved first)"),
                    Kind::Opencode => t!("opencode.json (ou .jsonc), pelo opencode mcp add (cópia guardada antes)", "opencode.json (or .jsonc), through opencode mcp add (copy saved first)"),
                };
                what.push(row(l, icons::SERVER, fmt(t!("MCP no {}", "MCP in {}"), &[&k.name()]), file, None));
            }
            if let Some(who) = crate::plan::skill_for(k, s.d.skill, env) {
                let dir = if k == Kind::Claude { "~\\.claude\\skills\\tarefas" } else { "~\\.agents\\skills\\tarefas" };
                what.push(row(l, icons::TASKS, fmt(t!("Skill /tarefas no {}", "/tarefas skill in {}"), &[&who]), fmt(t!("{} · uma sua com o mesmo nome nunca é trocada", "{} · one of yours with the same name is never replaced"), &[&dir]), None));
            }
        }
        for k in Kind::WSL.into_iter().filter(|k| s.d.wsl && s.d.mcp_wsl[*k as usize]) {
            let file = match k {
                Kind::Claude => t!("~/.claude.json da distro, pelo claude mcp add (cópia guardada antes)", "the distro's ~/.claude.json, through claude mcp add (copy saved first)"),
                _ => t!("~/.codex/config.toml da distro, pelo codex mcp add (cópia guardada antes)", "the distro's ~/.codex/config.toml, through codex mcp add (copy saved first)"),
            };
            what.push(row(l, icons::SERVER, fmt(t!("MCP no {} · {}", "MCP in {} · {}"), &[&k.name(), &s.d.distro]), file, None));
        }
        if s.d.statusline && env.claude.is_some() && !matches!(s.statusline, Some(claude::StatusLine::Ours)) {
            what.push(row(l, icons::GAUGE, t!("Status line do Claude Code", "Claude Code status line"), t!("~\\.claude\\settings.json · a anterior fica guardada para voltar", "~\\.claude\\settings.json · the previous one is kept to restore"), None));
        }
    }
    if s.reading_wsl() {
        what.push(row(l, icons::SEARCH, fmt(t!("Procurando agentes na {}…", "Looking for agents in {}…"), &[&s.d.distro]), t!("\"Aplicar\" espera a resposta", "\"Apply\" waits for the answer"), None));
    }
    let mut out = Vec::new();
    // O último "Aplicar" falhou: o motivo em cima, e a lista para tentar de novo.
    if !s.report.is_empty() {
        out.push(report(s, l));
    }
    out.push(panel(l, icons::LIST, t!("O que vai ser gravado", "What will be saved"), what));
    out
}

fn report<'a>(s: &'a Setup, l: &Look) -> Element<'a, Msg> {
    let rows: Vec<Element<'a, Msg>> = s
        .report
        .iter()
        .map(|r| {
            let (i, c) = if r.ok { (icons::CHECK, l.accent) } else { (icons::WARNING, l.critical()) };
            // Linha com caminho ou erro longo quebra e cresce (mínimo de 1 linha).
            let line = Row::new()
                .push(Space::new().width(0.0).height(ui::ROW_H_1))
                .push(container(icons::icon(i, ui::ICON, c)).width(ui::LIST_LEAD))
                .push(container(ui::body(l, r.text.as_str())).width(Length::Fill).padding([ui::SPACE_XS, 0.0]))
                .spacing(ui::PAD)
                .align_y(Alignment::Center);
            container(line).width(Length::Fill).padding([0.0, ui::ROW_PAD]).into()
        })
        .collect();
    let ok = s.report.iter().all(|r| r.ok);
    let (i, title) = if ok { (icons::CHECK, t!("Pronto", "Done")) } else { (icons::WARNING, t!("Com problemas", "Some things failed")) };
    panel(l, i, title, rows)
}

fn maintenance<'a>(s: &'a Setup, l: &Look) -> Vec<Element<'a, Msg>> {
    // Os três botões com a mesma largura, que cabe "Segure para remover".
    let act = |i, label, m| -> Element<'a, Msg> { kit::action(l, i, label, (!s.busy).then_some(Msg::Maint(m)), false).width(MAINT_W).into() };
    // Destrutivo: segurar 0,9 s (neutro; vermelho só enquanto segura).
    let p = s.hold.as_ref().map_or(0.0, |h| h.p);
    let remove: Element<'a, Msg> = container(frog_devland_ui::hold::wide(l, icons::DELETE, t!("Segure para remover", "Hold to remove"), p, Msg::HoldStart, Msg::HoldEnd)).width(MAINT_W).into();
    let rows = vec![
        row(l, icons::REFRESH, t!("Reparar integrações", "Repair integrations"), t!("Registra de novo o MCP e a skill (porta ou pasta do app mudou)", "Registers the MCP and skill again (port or app folder changed)"), Some(act(icons::REFRESH, t!("Reparar", "Repair"), Maint::Repair))),
        row(
            l,
            icons::DELETE,
            t!("Remover integrações", "Remove integrations"),
            t!("Tira o MCP dos agentes (no Windows e no WSL), as skills nossas, a nossa status line e o iniciar com o Windows", "Removes the MCP from agents (on Windows and in WSL), our skills, our status line and start with Windows"),
            Some(remove),
        ),
        row(l, icons::DOC, t!("Exportar diagnóstico", "Export diagnostics"), t!("Ambiente e log, sem nomes nem caminhos pessoais", "Environment and log, without personal names or paths"), Some(act(icons::DOC, t!("Exportar", "Export"), Maint::Diagnostics))),
    ];
    let mut v = vec![panel(l, icons::WRENCH, t!("Integrações", "Integrations"), rows)];
    if !s.report.is_empty() {
        v.push(report(s, l));
    }
    v
}

/// Segmentado alinhado com a coluna de texto das linhas (depois da caixa do ícone).
fn seg<'a>(e: Element<'a, Msg>) -> Element<'a, Msg> {
    kit::line(container(e).padding(Padding { left: ui::LIST_LEAD + ui::PAD, ..Padding::ZERO }), ui::ROW_H_1 + ui::GAP)
}
