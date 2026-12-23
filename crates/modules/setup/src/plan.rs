//! O rascunho do assistente (o que a pessoa escolheu) e o que o "Aplicar" e a "Manutenção" fazem (bloqueiam:
//! rodam fora da UI). Puro onde dá: `layout`, `folder_value`, `Draft::plan`.
use crate::{Line, Maint, Mode, SETUP_VERSION, Side, tarefas, tarefas_known};
use agents::{COUNT, Kind};
use frog_devland_config::edit::{Change, IslandSpec, SetupPlan};
use frog_devland_config::{Config, DOCKER_VALUES, LANGUAGES, MONITOR_VALUES, TERMINAL_VALUES};
use frog_devland_env::Env;
use frog_devland_i18n::{fmt, t};
use std::path::Path;

// Tabelas da tela: o valor vem das constantes da config (as mesmas do `normalize`); o rótulo fica aqui.
/// Idiomas: (valor na config, rótulo).
pub(crate) const LANGS: [(&str, &str); 3] = [(LANGUAGES[0], "auto"), (LANGUAGES[1], "Português"), (LANGUAGES[2], "English")];
/// Docker: (valor, rótulo pt, rótulo en).
pub(crate) const DOCKER: [(&str, &str, &str); 4] =
    [(DOCKER_VALUES[0], "Automático", "Automatic"), (DOCKER_VALUES[1], "Windows", "Windows"), (DOCKER_VALUES[2], "WSL", "WSL"), (DOCKER_VALUES[3], "Sem Docker", "No Docker")];
/// Terminal: (valor, rótulo pt, rótulo en).
pub(crate) const TERMINAL: [(&str, &str, &str); 3] = [(TERMINAL_VALUES[0], "Automático", "Automatic"), (TERMINAL_VALUES[1], "Windows Terminal", "Windows Terminal"), (TERMINAL_VALUES[2], "Console", "Console")];
/// Ilhas: (id e módulo no arquivo).
pub(crate) const ISLANDS: [&str; 4] = ["dev", "tasks", "agents", "swamp"];
/// Monitores: (valor, rótulo pt, rótulo en).
pub(crate) const MONITORS: [(&str, &str, &str); 3] = [(MONITOR_VALUES[0], "Principal", "Main"), (MONITOR_VALUES[1], "Secundário", "Secondary"), (MONITOR_VALUES[2], "Todos", "All")];

/// O que a pessoa escolheu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// `auto` | `pt-BR` | `en`.
    pub language: &'static str,
    /// Usar o WSL.
    pub wsl: bool,
    /// Distro (vazio = a padrão do WSL). Mostrada com a efetiva; só vai à config se a pessoa escolheu.
    pub distro: String,
    /// A pessoa escolheu a distro (senão a config fica como estava, ex.: vazia = a padrão).
    pub distro_set: bool,
    /// Havia WSL na detecção: só então "sem WSL" vira `wsl = "off"` (quem instalar depois vê o WSL).
    pub has_wsl: bool,
    /// Docker (`plan::DOCKER`).
    pub docker: &'static str,
    /// Terminal (`plan::TERMINAL`).
    pub terminal: &'static str,
    /// Pasta de projetos no Windows.
    pub projects: String,
    /// Pasta de projetos no WSL (caminho Linux).
    pub projects_wsl: String,
    /// Registrar o MCP, por agente (`Kind as usize`).
    pub mcp: PerAgent,
    /// Registrar a ponte do MCP nos agentes de dentro da distro ([`WslAgents`]).
    pub mcp_wsl: [bool; 2],
    /// Instalar `/tarefas`, por agente.
    pub skill: PerAgent,
    /// Exigir token no MCP.
    pub token: bool,
    /// Ilhas ligadas (`ISLANDS`).
    pub islands: [bool; 4],
    /// Monitor das ilhas.
    pub monitor: &'static str,
    /// O que fazer com versão nova.
    pub updates: frog_devland_config::UpdateMode,
    /// Ligar a nossa status line no Claude Code (limites na ilha dos agentes).
    pub statusline: bool,
}

/// Uma escolha por agente (`Kind as usize`).
pub type PerAgent = [bool; COUNT];

/// A skill vai uma vez por pasta (`~/.agents/skills` serve a vários agentes): se `k` é o primeiro dos marcados e
/// encontrados que usa a pasta, os nomes de todos eles. Puro.
pub(crate) fn skill_for(k: Kind, skill: PerAgent, env: &Env) -> Option<String> {
    let dir = |k: Kind| k.skills_dir(Path::new("~"));
    let mut all = Kind::ALL.into_iter().filter(|x| skill[*x as usize] && x.exe(env).is_some() && dir(*x) == dir(k)).peekable();
    (all.peek() == Some(&k)).then(|| names(&all.map(Kind::name).collect::<Vec<_>>()))
}

/// "a", "a e b", "a, b e c". Puro.
pub(crate) fn names(v: &[&str]) -> String {
    match v {
        [rest @ .., last] if !rest.is_empty() => format!("{} {} {last}", rest.join(", "), t!("e", "and")),
        _ => v.concat(),
    }
}

fn known(v: &str, list: &[&'static str]) -> &'static str {
    list.iter().copied().find(|x| *x == v).unwrap_or(list[0])
}

impl Draft {
    /// Da config atual. 1ª execução: token ligado e as ilhas do padrão (Dev + Task Land).
    pub fn from_config(cfg: &Config, mode: Mode) -> Self {
        let n = &cfg.nilo;
        let has = |m: &str| cfg.islands.iter().any(|i| i.visible && i.module == frog_devland_config::module_id(m));
        let monitor = cfg.islands.iter().find(|i| i.visible).map_or("primary", |i| i.monitor.key());
        Self {
            language: known(&cfg.language, LANGUAGES),
            wsl: n.wsl != "off",
            distro: n.distro.clone(),
            distro_set: false,
            has_wsl: true,
            docker: known(&n.docker, DOCKER_VALUES),
            terminal: known(&n.terminal, TERMINAL_VALUES),
            projects: n.projects.clone(),
            projects_wsl: n.projects_wsl.clone(),
            mcp: [true; COUNT],
            mcp_wsl: [false; 2],
            skill: [true; COUNT],
            token: mode == Mode::First || !cfg.mcp.token.is_empty(),
            islands: ISLANDS.map(has),
            monitor: known(monitor, MONITOR_VALUES),
            updates: cfg.update_mode(),
            statusline: false,
        }
    }

    /// Ajusta ao que foi detectado: sem WSL, desliga; distro inexistente vira a padrão; agente ausente não
    /// é marcado. Na 1ª execução, liga a ilha dos agentes se houver algum.
    pub fn fill_from_env(&mut self, env: &Env, mode: Mode) {
        self.has_wsl = env.has_wsl();
        if !self.has_wsl {
            self.wsl = false;
        }
        if !env.distros.iter().any(|d| d.name.eq_ignore_ascii_case(&self.distro)) {
            self.distro = env.default_distro().unwrap_or_default().to_owned();
        }
        let found = Kind::ALL.map(|k| k.exe(env).is_some());
        self.statusline &= found[0];
        for (i, f) in found.iter().enumerate() {
            self.mcp[i] &= f;
            self.skill[i] &= f;
        }
        // O Antigravity sozinho não liga a ilha: as sessões dele não aparecem.
        if mode == Mode::First && Kind::ALL.iter().any(|k| *k != Kind::Antigravity && found[*k as usize]) {
            self.islands[2] = true;
        }
    }

    /// Os agentes da distro chegaram: na 1ª execução marca os que ainda não têm a ponte; em
    /// "Revisar", nenhum (o que já está lá aparece como registrado).
    pub fn fill_from_wsl(&mut self, w: &WslAgents, mode: Mode) {
        self.mcp_wsl = match &w.state {
            WslState::Ready { found, registered, taken } if mode == Mode::First => std::array::from_fn(|i| found[i] && !registered[i] && !taken[i]),
            _ => [false; 2],
        };
    }

    /// "Revisar": MCP e skill partem do que já está nos agentes (só fica marcado o que já é nosso). Junta-se
    /// com `fill_from_env` em qualquer ordem (os dois só desmarcam).
    pub fn fill_from_agents(&mut self, mcp: PerAgent, skill: PerAgent) {
        for i in 0..COUNT {
            self.mcp[i] &= mcp[i];
            self.skill[i] &= skill[i];
        }
    }
}

/// A status line começa ligada? 1ª execução: se não há nenhuma ou já é a nossa (a de outro programa só se
/// a pessoa pedir). "Revisar": só se já é a nossa. Puro.
pub(crate) fn statusline_default(l: Option<&claude::StatusLine>, mode: Mode) -> bool {
    match mode {
        Mode::First => matches!(l, Some(claude::StatusLine::None | claude::StatusLine::Ours)),
        Mode::Review => matches!(l, Some(claude::StatusLine::Ours)),
    }
}

/// O que já está nos agentes (lido fora da UI, só para o "Revisar"): MCP registrado e skill nossa, por
/// agente (`Kind as usize`). Bloqueia (disco).
pub(crate) fn integrations() -> (PerAgent, PerAgent) {
    let Some(home) = frog_devland_win::system::user_profile() else { return ([false; COUNT], [false; COUNT]) };
    let name = frog_devland_win::app::app_name();
    (Kind::ALL.map(|k| agents::is_registered(k, home, name)), Kind::ALL.map(|k| agents::skill_is_ours(k, home, "tarefas")))
}

/// O que há nos agentes de dentro da distro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WslState {
    /// Desligada: nada foi lido (o app não liga o WSL).
    Off,
    /// Ligada, mas não respondeu (o motivo).
    Failed(String),
    /// Lida, por agente (`Kind as usize`).
    Ready {
        /// Instalado lá dentro.
        found: [bool; 2],
        /// Já tem a ponte.
        registered: [bool; 2],
        /// Já tem um servidor de outra origem com o nosso nome (nunca trocado).
        taken: [bool; 2],
    },
}

/// Os agentes da distro, lidos ao entrar no passo Agentes (fora da UI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WslAgents {
    /// Distro lida.
    pub distro: String,
    /// O que respondeu.
    pub state: WslState,
}

/// A distro, se está rodando agora. Bloqueia.
fn open_distro(distro: &str) -> Result<agents::wsl::Distro, WslState> {
    match nilo::distro_running_checked(distro) {
        Some(true) => {}
        Some(false) => return Err(WslState::Off),
        None => return Err(WslState::Failed(t!("o WSL não respondeu", "WSL didn't respond").into())),
    }
    claude::wsl_user_home(distro).and_then(|h| nilo::agents_distro(distro, h)).ok_or_else(|| WslState::Failed(t!("não deu para ler a pasta do usuário", "couldn't read the user folder").into()))
}

/// Lê [`WslAgents`]. Bloqueia.
pub(crate) fn wsl_agents(distro: String) -> WslAgents {
    use agents::wsl::{Entry, entry, probe};
    let read = |d: agents::wsl::Distro| -> Result<WslState, String> {
        let p = probe(&d)?;
        let mut e = [Entry::Missing, Entry::Missing];
        for k in Kind::WSL {
            e[k as usize] = entry(&d, &p, k, frog_devland_win::app::app_name())?;
        }
        let registered = e.each_ref().map(|e| matches!(e, Entry::Bridge(_)));
        Ok(WslState::Ready { found: Kind::WSL.map(|k| p.exe[k as usize].is_some() || registered[k as usize]), registered, taken: e.map(|e| e == Entry::Other) })
    };
    let state = open_distro(&distro).map_or_else(|e| e, |d| read(d).unwrap_or_else(WslState::Failed));
    WslAgents { distro, state }
}

/// Distros onde o app pôs a ponte, uma por linha (`%LOCALAPPDATA%\<app>\ponte-wsl.txt`): "Remover" e "Reparar"
/// acham a de uma distro que não é mais a da config.
fn bridge_file() -> Option<std::path::PathBuf> {
    frog_devland_win::app::local_dir().map(|d| d.join("ponte-wsl.txt"))
}

fn bridge_distros() -> Vec<String> {
    let text = bridge_file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    text.lines().map(str::trim).filter(|l| !l.is_empty()).take(32).map(str::to_owned).collect()
}

fn remember_bridge(distro: &str, on: bool) -> Result<(), String> {
    let mut v = bridge_distros();
    v.retain(|d| d != distro);
    if on {
        v.push(distro.to_owned());
    }
    let p = bridge_file().ok_or(t!("pasta do app indisponível", "app folder unavailable"))?;
    std::fs::write(&p, v.join("\n")).map_err(|e| format!("{}: {e}", p.display()))
}

/// Onde pode haver uma ponte: as guardadas e a da config.
fn bridge_places(config: Option<&str>) -> Vec<String> {
    let mut v = bridge_distros();
    if let Some(c) = config.filter(|c| !v.iter().any(|d| d == c)) {
        v.push(c.to_owned());
    }
    v
}

fn wsl_line(ok: &'static str, bad: &'static str, k: Kind, distro: &str, r: Result<(), String>) -> Line {
    match r {
        Ok(()) => line(true, fmt(ok, &[&k.name(), &distro])),
        Err(e) => line(false, fmt(bad, &[&k.name(), &distro, &e])),
    }
}

fn state_text(s: WslState) -> String {
    match s {
        WslState::Failed(e) => e,
        _ => t!("a distro está desligada", "the distro is off").into(),
    }
}

/// Registra a ponte nos agentes marcados da distro. Bloqueia.
fn agents_in_wsl(distro: &str, mcp: [bool; 2], out: &mut Vec<Line>) {
    if mcp == [false; 2] {
        return;
    }
    let ready = open_distro(distro).map_err(state_text).and_then(|d| agents::wsl::probe(&d).map(|p| (d, p)));
    let mut any = false;
    for k in Kind::WSL.into_iter().filter(|k| mcp[*k as usize]) {
        let r = ready.as_ref().map_err(Clone::clone).and_then(|(d, p)| agents::wsl::register(d, p, k, frog_devland_win::app::app_name()));
        any |= r.is_ok();
        out.push(wsl_line(t!("MCP registrado no {} · {}", "MCP registered in {} · {}"), t!("{} · {}: MCP não registrado ({})", "{} · {}: MCP not registered ({})"), k, distro, r));
    }
    // Sem a anotação, "Remover" só acharia esta distro enquanto ela fosse a da config.
    if let Some(e) = any.then(|| remember_bridge(distro, true)).and_then(Result::err) {
        out.push(line(false, fmt(t!("{}: a ponte foi registrada, mas não anotada ({})", "{}: the bridge was registered, but not noted down ({})"), &[&distro, &e])));
    }
}

/// Registra de novo onde já há a ponte. Bloqueia.
fn repair_wsl(config: Option<&str>, out: &mut Vec<Line>) {
    let known = bridge_distros();
    for distro in bridge_places(config) {
        match wsl_agents(distro.clone()).state {
            WslState::Ready { registered, .. } => agents_in_wsl(&distro, registered, out),
            s if known.contains(&distro) => out.push(line(false, fmt(t!("{}: a ponte de lá não foi conferida ({})", "{}: the bridge there wasn't checked ({})"), &[&distro, &state_text(s)]))),
            _ => {}
        }
    }
}

/// Tira a ponte dos agentes de cada distro (desligada: só avisa, se o app pôs uma lá). Bloqueia.
fn remove_from_wsl(config: Option<&str>, name: &str, out: &mut Vec<Line>) {
    let known = bridge_distros();
    for distro in bridge_places(config) {
        let ready = open_distro(&distro).map_err(state_text).and_then(|d| agents::wsl::probe(&d).map(|p| (d, p)));
        let (d, p) = match ready {
            Ok(x) => x,
            Err(e) => {
                if known.contains(&distro) {
                    out.push(line(false, fmt(t!("{}: a ponte continua lá ({}). Com a distro ligada, remova de novo", "{}: the bridge is still there ({}). With the distro running, remove again"), &[&distro, &e])));
                }
                continue;
            }
        };
        let mut clean = true;
        for k in Kind::WSL {
            let r = agents::wsl::unregister(&d, &p, k, name);
            clean &= r.is_ok();
            if r != Ok(false) {
                out.push(wsl_line(t!("MCP retirado do {} · {}", "MCP removed from {} · {}"), t!("{} · {}: MCP não retirado ({})", "{} · {}: MCP not removed ({})"), k, &distro, r.map(|_| ())));
            }
        }
        if clean {
            // Se ficar anotada, o próximo "Remover" confere de novo e não acha nada.
            let _ = remember_bridge(&distro, false);
        }
    }
}

impl Draft {
    /// O plano para a config. `orig` = ilhas ao abrir (o layout só é refeito se o conjunto mudou ou na 1ª
    /// execução); `token` = o token novo (se for ligar agora).
    pub fn plan(&self, mode: Mode, orig: [bool; 4], token: Option<String>) -> SetupPlan {
        let s = |v: &str| v.to_owned();
        let mut dev = vec![
            (s("wsl"), s(if self.wsl || !self.has_wsl { "auto" } else { "off" })),
            (s("docker"), s(self.docker)),
            (s("terminal"), s(self.terminal)),
            (s("projects"), self.projects.clone()),
            (s("projects_wsl"), self.projects_wsl.clone()),
        ];
        // O perfil do WT não é derivado da distro (os nomes costumam diferir): fica o que estava.
        if self.distro_set && !self.distro.is_empty() {
            dev.push((s("distro"), self.distro.clone()));
        }
        let islands = (mode == Mode::First || orig != self.islands).then(|| layout(self.islands, self.monitor));
        SetupPlan { language: Some(s(self.language)), dev, islands, mcp_token: token, setup: Some(SETUP_VERSION), updates: Some(self.updates) }
    }
}

/// Áreas na grade 12×8 para as ilhas ligadas: Dev nas 3 colunas da direita; Task Land no resto à
/// esquerda; agentes e Swamp numa coluna de 4 entre as duas (empilhadas se as duas). Puro.
pub fn layout(on: [bool; 4], monitor: &str) -> Vec<IslandSpec> {
    let [dev, tasks, agents, swamp] = on;
    let width: u8 = if dev { 9 } else { 12 };
    let mut out = Vec::new();
    let mut push = |i: usize, area: [u8; 4]| out.push(IslandSpec { id: ISLANDS[i].into(), module: ISLANDS[i].into(), area, monitor: monitor.into() });
    let side = u8::from(agents) + u8::from(swamp);
    let col = if tasks && side > 0 { 4 } else if tasks { 0 } else { width };
    if tasks {
        push(1, [0, 0, width - col, 8]);
    }
    let x = width - col;
    match (agents, swamp, tasks) {
        (true, true, true) => {
            push(2, [x, 0, col, 4]);
            push(3, [x, 4, col, 4]);
        }
        (true, true, false) => {
            push(2, [0, 0, width / 2, 8]);
            push(3, [width / 2, 0, width - width / 2, 8]);
        }
        (true, false, _) => push(2, [x, 0, col, 8]),
        (false, true, _) => push(3, [x, 0, col, 8]),
        _ => {}
    }
    if dev {
        push(0, [9, 0, 3, 8]);
    }
    out
}

/// Pasta escolhida no seletor → valor da config: no Windows, o caminho; no WSL, o caminho Linux dentro de
/// `\\wsl.localhost\<distro>\…` (ou `\\wsl$`; `nilo::linux_path`). `None` se não for da distro. Puro.
pub(crate) fn folder_value(side: Side, p: &Path, distro: &str) -> Option<String> {
    match side {
        Side::Windows => frog_devland_env::local_path(p).then(|| p.to_string_lossy().into_owned()),
        Side::Wsl => nilo::linux_path(p, distro),
    }
}

fn line(ok: bool, text: String) -> Line {
    Line { ok, text }
}

/// Registra o MCP e a skill nos agentes marcados (os que existem). Bloqueia.
fn agents(env: &Env, mcp: PerAgent, skill: PerAgent, port: u16, token: Option<&str>, out: &mut Vec<Line>) {
    let Some(home) = frog_devland_win::system::user_profile() else { return };
    let name = frog_devland_win::app::app_name();
    for k in Kind::ALL {
        let Some(exe) = k.exe(env) else { continue };
        if mcp[k as usize] {
            match agents::register_mcp(k, exe, home, name, &nilo::mcp_url(port), token) {
                Ok(()) => out.push(line(true, fmt(t!("MCP registrado no {}", "MCP registered in {}"), &[&k.name()]))),
                Err(e) => out.push(line(false, fmt(t!("{}: MCP não registrado ({})", "{}: MCP not registered ({})"), &[&k.name(), &e]))),
            }
        }
        // As pastas de skills são de todas as instâncias: a de teste não mexe nelas.
        let Some(who) = skill_for(k, skill, env) else { continue };
        if !frog_devland_win::app::is_default() {
            out.push(line(true, fmt(t!("{}: skill não instalada (instância de teste)", "{}: skill not installed (test instance)"), &[&who])));
        } else {
            match agents::install_skill(k, home, "tarefas", tarefas(), &tarefas_known()) {
                Ok(p) if p.extension().is_some_and(|x| x == "novo") => {
                    out.push(line(true, fmt(t!("Skill /tarefas no {}: a sua versão ficou; a nova está em {}", "/tarefas skill in {}: your version stayed; the new one is in {}"), &[&who, &p.display()])));
                }
                Ok(p) => out.push(line(true, fmt(t!("Skill /tarefas no {}: {}", "/tarefas skill in {}: {}"), &[&who, &p.display()]))),
                Err(e) => out.push(line(false, fmt(t!("{}: skill não instalada ({})", "{}: skill not installed ({})"), &[&who, &e]))),
            }
        }
    }
}

/// O "Aplicar". Bloqueia.
pub(crate) fn apply(d: &Draft, mode: Mode, orig: [bool; 4], had_token: bool, env: &Env, dir: &Path, port: u16) -> Vec<Line> {
    let mut out = Vec::new();
    // Token: liga = gera um novo (se ainda não havia); desliga = apaga.
    let token = match (d.token, had_token) {
        (true, false) => frog_devland_win::system::random_hex(24),
        (false, true) => Some(String::new()),
        _ => None,
    };
    let plan = d.plan(mode, orig, token.clone());
    match frog_devland_config::edit::apply(dir, &Change::Setup(Box::new(plan))) {
        Ok(()) => out.push(line(true, t!("Configuração gravada", "Settings saved").into())),
        Err(e) => {
            out.push(line(false, fmt(t!("Configuração não gravada: {}", "Settings not saved: {}"), &[&e])));
            return out;
        }
    }
    // O token que vale agora (o novo, ou o que já estava na config).
    let current = token.filter(|t| !t.is_empty()).or_else(|| frog_devland_config::load(dir).ok().map(|l| l.config.mcp.token).filter(|t| !t.is_empty()));
    agents(env, d.mcp, d.skill, port, current.as_deref(), &mut out);
    if d.wsl {
        agents_in_wsl(&d.distro, d.mcp_wsl, &mut out);
    }
    if d.statusline && env.claude.is_some() && !matches!(claude::statusline_state(), Ok(claude::StatusLine::Ours)) {
        match claude::statusline_on() {
            Ok(()) => out.push(line(true, t!("Status line do Claude Code ligada (a anterior foi guardada)", "Claude Code status line turned on (the previous one was saved)").into())),
            Err(e) => out.push(line(false, fmt(t!("Status line não ligada: {}", "Status line not turned on: {}"), &[&e]))),
        }
    }
    out
}

/// "Manutenção" (`distro` = a da config, `None` sem WSL). Bloqueia.
pub(crate) fn maintain(a: Maint, env: &Env, dir: &Path, port: u16, distro: Option<&str>) -> Vec<Line> {
    let mut out = Vec::new();
    match a {
        Maint::Repair => {
            // Só onde já há algo nosso: Reparar não liga nada que a pessoa não escolheu.
            let token = frog_devland_config::load(dir).ok().map(|l| l.config.mcp.token).filter(|t| !t.is_empty());
            let (mcp, skill) = integrations();
            repair_wsl(distro, &mut out);
            if !mcp.contains(&true) && !skill.contains(&true) && out.is_empty() {
                out.push(line(true, t!("Nada nosso registrado nos agentes: use o passo Agentes", "Nothing of ours registered in the agents: use the Agents step").into()));
            }
            agents(env, mcp, skill, port, token.as_deref(), &mut out);
        }
        Maint::Remove => {
            let home = frog_devland_win::system::user_profile();
            let name = frog_devland_win::app::app_name();
            for k in Kind::ALL {
                // Nos agentes novos, só onde há registro (nos outros, a busca no arquivo pode não ver uma pasta própria).
                let there = |h: &Path| agents::is_registered(k, h, name);
                if let Some(home) = home.filter(|h| there(h) || (Kind::WSL.contains(&k) && k.exe(env).is_some())) {
                    out.push(match agents::unregister_mcp(k, k.exe(env), home, name) {
                        Ok(()) => line(true, fmt(t!("MCP retirado do {}", "MCP removed from {}"), &[&k.name()])),
                        Err(e) if there(home) => line(false, fmt(t!("MCP não retirado do {}: {}", "MCP not removed from {}: {}"), &[&k.name(), &e])),
                        Err(_) => line(false, fmt(t!("MCP não retirado do {} (talvez não estivesse lá)", "MCP not removed from {} (maybe it wasn't there)"), &[&k.name()])),
                    });
                }
                // A nossa (com a marca) e a cópia `.novo` que ficou ao lado da do usuário.
                if let Some(home) = home.filter(|_| frog_devland_win::app::is_default() && Kind::SKILL_DIRS.contains(&k)) {
                    let place = k.skills_dir(Path::new("~")).display().to_string();
                    match agents::remove_skill(k, home, "tarefas", &tarefas_known()) {
                        Ok(Some(true)) => out.push(line(true, fmt(t!("Skill /tarefas retirada de {}; a sua versão ficou em SKILL.md.bak", "/tarefas skill removed from {}; your version was kept as SKILL.md.bak"), &[&place]))),
                        Ok(Some(false)) => out.push(line(true, fmt(t!("Skill /tarefas retirada de {}", "/tarefas skill removed from {}"), &[&place]))),
                        Ok(None) => {}
                        Err(e) => out.push(line(false, fmt(t!("Skill /tarefas não retirada de {} ({})", "/tarefas skill not removed from {} ({})"), &[&place, &e]))),
                    }
                }
            }
            remove_from_wsl(distro, name, &mut out);
            if frog_devland_win::registry::autostart_enabled() {
                let ok = frog_devland_win::registry::set_autostart(false).is_ok();
                out.push(line(ok, t!("Iniciar com o Windows desligado", "Start with Windows turned off").into()));
            }
            // A nossa status line sai e volta a anterior (a instância de teste não mexe nela).
            if frog_devland_win::app::is_default() && matches!(claude::statusline_state(), Ok(claude::StatusLine::Ours)) {
                match claude::statusline_off() {
                    Ok(()) => out.push(line(true, t!("Status line do Claude Code desligada (a anterior voltou)", "Claude Code status line turned off (the previous one is back)").into())),
                    Err(e) => out.push(line(false, fmt(t!("Status line não desligada: {}", "Status line not turned off: {}"), &[&e]))),
                }
            }
        }
        Maint::Diagnostics => out.push(diagnostics(env)),
    }
    out
}

/// Diagnóstico sem dados pessoais: ambiente detectado + fim do log, com o perfil e o usuário trocados por
/// marcadores. Grava em `%LOCALAPPDATA%\<app>\diagnostico.txt` e mostra no Explorer. Bloqueia.
fn diagnostics(env: &Env) -> Line {
    let Some(dir) = frog_devland_win::app::local_dir() else { return line(false, t!("Pasta do app indisponível", "App folder unavailable").into()) };
    let mut s = format!("Frog Devland {}\n", env!("CARGO_PKG_VERSION"));
    s.push_str(&format!("Windows UI: {}\n", frog_devland_win::system::locale_name().unwrap_or("?")));
    s.push_str(&format!("WSL: {} distro(s) {:?}\n", env.distros.len(), env.distros.iter().map(|d| format!("{} v{}", d.name, d.version)).collect::<Vec<_>>()));
    s.push_str(&format!("Containers (Windows): {}\nWindows Terminal: {}\n", env.containers.as_ref().map_or("-", |(e, _)| e.name()), env.wt.is_some()));
    s.push_str(&format!("Shells: {:?}\nEditors: {:?}\nAgents: {:?}\n", env.shells.iter().map(|x| x.kind).collect::<Vec<_>>(), env.editors.iter().map(|e| e.kind.key()).collect::<Vec<_>>(), Kind::ALL.into_iter().filter(|k| k.exe(env).is_some()).map(Kind::id).collect::<Vec<_>>()));
    let log = std::fs::read_to_string(dir.join("frog-devland.log")).unwrap_or_default();
    let tail: Vec<&str> = log.lines().rev().take(200).collect();
    s.push_str("\n--- log ---\n");
    for l in tail.into_iter().rev() {
        s.push_str(l);
        s.push('\n');
    }
    let pc = std::env::var("COMPUTERNAME").ok();
    let s = anonymize(&s, frog_devland_win::system::user_profile(), pc.as_deref());
    let p = dir.join("diagnostico.txt");
    match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&p, s)) {
        Ok(()) => {
            let _com = frog_devland_win::launch::com_sta();
            let _ = frog_devland_win::launch::select_in_explorer(&p);
            line(true, fmt(t!("Diagnóstico salvo em {}", "Diagnostics saved to {}"), &[&p.display()]))
        }
        Err(e) => line(false, e.to_string()),
    }
}

/// Troca, sem diferenciar maiúsculas (ASCII), cada `from` por `to`. Puro.
fn replace_ci(s: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return s.to_owned();
    }
    let (hay, needle) = (s.to_ascii_lowercase(), from.to_ascii_lowercase());
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for (i, _) in hay.match_indices(&needle) {
        if i >= last {
            out.push_str(&s[last..i]);
            out.push_str(to);
            last = i + needle.len();
        }
    }
    out.push_str(&s[last..]);
    out
}

/// Troca por marcadores: o perfil (com `\` e `/`), o usuário (também no nome curto `FULANO~1`), o usuário
/// do Linux em `/home/<x>` e o nome do PC. Sem diferenciar maiúsculas. Puro.
pub(crate) fn anonymize(s: &str, profile: Option<&Path>, computer: Option<&str>) -> String {
    let mut out = s.to_owned();
    if let Some(p) = profile {
        let full = p.to_string_lossy().into_owned();
        out = replace_ci(&out, &full, "%USERPROFILE%");
        out = replace_ci(&out, &full.replace('\\', "/"), "%USERPROFILE%");
        let user = p.file_name().map(|u| u.to_string_lossy().into_owned()).unwrap_or_default();
        if user.chars().count() >= 3 {
            out = replace_ci(&out, &user, "<usuario>");
        }
        // Nome curto 8.3: as 6 primeiras letras/dígitos + `~`.
        let short: String = user.chars().filter(char::is_ascii_alphanumeric).take(6).collect();
        if user.chars().count() > 8 && short.len() >= 3 {
            out = replace_ci(&out, &format!("{short}~"), "<usuario>~");
        }
    }
    if let Some(c) = computer.filter(|c| c.chars().count() >= 3) {
        out = replace_ci(&out, c, "<pc>");
    }
    for sep in ['/', '\\'] {
        let key = format!("{sep}home{sep}");
        let mut res = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(i) = rest.find(&key) {
            res.push_str(&rest[..i + key.len()]);
            rest = &rest[i + key.len()..];
            let end = rest.find(|c: char| c == sep || c.is_whitespace() || c == '"' || c == '\'').unwrap_or(rest.len());
            if end > 0 && !rest[..end].starts_with('<') {
                res.push_str("<usuario>");
                rest = &rest[end..];
            }
        }
        res.push_str(rest);
        out = res;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_never_overlaps() {
        for bits in 0u8..16 {
            let on = [bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0];
            let l = layout(on, "primary");
            assert_eq!(l.len(), on.iter().filter(|x| **x).count(), "{on:?}");
            let cells: Vec<_> = l.iter().map(|s| frog_devland_config::Cells::from_arr(s.area)).collect();
            for (i, a) in cells.iter().enumerate() {
                assert!(a.valid(), "{on:?} {a:?}");
                for b in &cells[i + 1..] {
                    assert!(!a.overlaps(*b), "{on:?}: {a:?} × {b:?}");
                }
            }
        }
        let all = layout([true; 4], "primary");
        assert_eq!(all.iter().map(|s| (s.id.as_str(), s.area)).collect::<Vec<_>>(), [("tasks", [0, 0, 5, 8]), ("agents", [5, 0, 4, 4]), ("swamp", [5, 4, 4, 4]), ("dev", [9, 0, 3, 8])]);
    }

    #[test]
    fn screen_tables_cover_the_config_values() {
        assert_eq!(LANGS.map(|x| x.0), LANGUAGES);
        assert_eq!(DOCKER.map(|x| x.0), DOCKER_VALUES);
        assert_eq!(TERMINAL.map(|x| x.0), TERMINAL_VALUES);
        assert_eq!(MONITORS.map(|x| x.0), MONITOR_VALUES);
    }

    #[test]
    fn review_starts_from_what_is_in_the_agents() {
        let cfg = frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).unwrap().config;
        let env = Env { claude: Some("C:\\c.exe".into()), codex: Some("C:\\x.exe".into()), ..Env::default() };
        // Em qualquer ordem: os dois só desmarcam.
        let mut a = Draft::from_config(&cfg, Mode::Review);
        a.fill_from_env(&env, Mode::Review);
        // Pasta de skills dividida: uma linha só, no primeiro marcado que existe, com os nomes de todos.
        let e = Env { copilot: Some("c".into()), opencode: Some("o".into()), ..Env::default() };
        assert_eq!(Kind::ALL.map(|k| skill_for(k, [true; COUNT], &e).is_some()), [false, false, true, false, false]);
        assert!(skill_for(Kind::Copilot, [true; COUNT], &e).unwrap().ends_with(" opencode"));
        assert_eq!((names(&["a"]), names(&[])), ("a".into(), String::new()));
        assert_eq!(skill_for(Kind::Copilot, [false; COUNT], &e), None);
        a.fill_from_agents([true, false, false, false, false], [false, true, false, false, false]);
        let mut b = Draft::from_config(&cfg, Mode::Review);
        b.fill_from_agents([true, false, false, false, false], [false, true, false, false, false]);
        b.fill_from_env(&env, Mode::Review);
        assert_eq!((a.mcp, a.skill), ([true, false, false, false, false], [false, true, false, false, false]));
        assert_eq!(a, b);
        let w = WslAgents { distro: "Ubuntu".into(), state: WslState::Ready { found: [true, true], registered: [false, true], taken: [false, false] } };
        a.fill_from_wsl(&w, Mode::Review);
        b.fill_from_wsl(&w, Mode::First);
        assert_eq!((a.mcp_wsl, b.mcp_wsl), ([false, false], [true, false]), "1ª execução: só onde falta; Revisar: nada");
        use claude::StatusLine as S;
        assert!(statusline_default(Some(&S::None), Mode::First) && statusline_default(Some(&S::Ours), Mode::First));
        assert!(!statusline_default(Some(&S::None), Mode::Review), "Revisar: só se já é a nossa");
        assert!(statusline_default(Some(&S::Ours), Mode::Review));
        assert!(!statusline_default(Some(&S::Other("x".into())), Mode::First) && !statusline_default(None, Mode::First));
    }

    #[test]
    fn wsl_folder_from_picker() {
        let f = |s: &str| folder_value(Side::Wsl, Path::new(s), "Ubuntu");
        assert_eq!(f(r"\\wsl.localhost\Ubuntu\home\eu\projects").as_deref(), Some("/home/eu/projects"));
        assert_eq!(f(r"\\wsl$\ubuntu\home\eu").as_deref(), Some("/home/eu"));
        assert_eq!(f(r"\\wsl.localhost\Debian\home"), None, "outra distro");
        assert_eq!(f(r"C:\x"), None);
        assert_eq!(folder_value(Side::Windows, Path::new(r"C:\Users\eu\p"), "").as_deref(), Some(r"C:\Users\eu\p"));
        assert_eq!(folder_value(Side::Windows, Path::new(r"\\srv\p"), ""), None);
    }

    #[test]
    fn anonymized_diagnostics() {
        let p = Path::new(r"C:\Users\fulano");
        let s = anonymize(r"abrindo c:\users\FULANO\x e C:/Users/fulano/y por Fulano no PC-CASA, /home/fu/p e \\wsl.localhost\U\home\fu\q", Some(p), Some("pc-casa"));
        assert_eq!(s, r"abrindo %USERPROFILE%\x e %USERPROFILE%/y por <usuario> no <pc>, /home/<usuario>/p e \\wsl.localhost\U\home\<usuario>\q");
        let long = Path::new(r"C:\Users\fulanodetal");
        assert_eq!(anonymize(r"C:\Users\FULANO~1\AppData", Some(long), None), r"C:\Users\<usuario>~1\AppData");
    }

    #[test]
    fn draft_plan_first_run() {
        let cfg = frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).unwrap().config;
        let mut d = Draft::from_config(&cfg, Mode::First);
        let env = Env { claude: Some("C:\\c.exe".into()), ..Env::default() };
        d.fill_from_env(&env, Mode::First);
        assert!(!d.wsl, "sem distro, sem WSL");
        assert_eq!((d.mcp, d.islands), ([true, false, false, false, false], [true, true, true, false]), "Codex ausente; ilha dos agentes ligada");
        let p = d.plan(Mode::First, d.islands, Some("tok".into()));
        assert_eq!(p.setup, Some(SETUP_VERSION));
        // Sem WSL na máquina: fica `auto` (quem instalar depois vê o WSL); nada de distro nem perfil.
        assert!(p.islands.is_some() && p.dev.iter().any(|(k, v)| k == "wsl" && v == "auto"));
        assert!(!p.dev.iter().any(|(k, _)| k == "distro" || k == "terminal_profile"));
    }

    #[test]
    fn distro_only_when_chosen_and_wsl_off_only_by_choice() {
        let cfg = frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).unwrap().config;
        let mut d = Draft::from_config(&cfg, Mode::First);
        let distro = |n: &str, def| frog_devland_env::Distro { name: n.into(), base: std::path::PathBuf::new(), version: 2, default: def };
        let env = Env { distros: vec![distro("Ubuntu", true), distro("Debian", false)], ..Env::default() };
        d.fill_from_env(&env, Mode::First);
        assert_eq!(d.distro, "Ubuntu", "mostra a padrão");
        let p = d.plan(Mode::First, d.islands, None);
        assert!(!p.dev.iter().any(|(k, _)| k == "distro"), "não escolheu: a config fica vazia (= a padrão)");
        d.distro = "Debian".into();
        d.distro_set = true;
        d.wsl = false;
        let p = d.plan(Mode::First, d.islands, None);
        assert!(p.dev.iter().any(|(k, v)| k == "distro" && v == "Debian"));
        assert!(p.dev.iter().any(|(k, v)| k == "wsl" && v == "off"), "havia WSL e a pessoa desligou");
    }
}
