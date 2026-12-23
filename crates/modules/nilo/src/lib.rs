//! Ilha Dev (`module = "nilo"`): trilho com Geral, Desenvolvimento, Projetos, Docker, Processos, Limpeza e Opções; preenche as células da ilha.
//! Coleta na thread `devland-nilo` a cada [`TICK`] (exceção de timer, ADR 0002); Docker por eventos;
//! Android e pastas sob demanda; ações em threads curtas, sem shell. Animações só enquanto há algo animando.
//! Adapta-se à máquina (`frog-devland-env`, detectado fora da UI): WSL opcional, Docker no Windows ou no
//! WSL, Windows Terminal ou console; os valores efetivos ([`Eff`]) saem da config + ambiente, nunca na view.
mod actions;
mod android;
mod cleanup;
mod dev;
mod docker;
#[cfg(feature = "fixture")]
mod fixture;
mod general;
mod hold;
mod mcp;
mod options;
mod procs;
mod projects;
pub mod updates;
mod views;
mod views_cleanup;
mod views_dev;
mod views_procs;

pub use actions::{agent_resume_wsl, agents_distro, bg, claude_exe, claude_resume, codex_exe, codex_resume, distro_running_checked, wsl_home};
/// A regra é a do crate `agents` (reexportada para a Swamp Land, que não depende dele).
pub use agents::session_id_ok;
/// Limpeza compartilhada com o Wooglet (lar em `swamp`): a skill, as notas da máquina e a escrita segura.
pub mod limpeza {
    pub use crate::cleanup::{ensure_notes, notes_dir, real_dir, skill, write_if_changed};
}
pub use options::{Ctx, linux_path, mcp_url};

use frog_devland_config::Nilo as Cfg;
use frog_devland_env::{Docker as Backend, Editor, EditorKind, ShellKind, Terminal};
use frog_devland_ui::kit::{self, Badge};
use frog_devland_ui::{self as ui, Look};
use frog_devland_win::sysinfo::{Apps, Sample, Sampler, Wsl};
use hold::{Hold, Target};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::icons;
use iced::futures::{SinkExt, StreamExt};
use iced::widget::{Column, Row, sensor};
use iced::{Element, Length, Subscription, Task};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Intervalo de coleta.
pub const TICK: Duration = Duration::from_secs(1);
/// O snapshot de processos (WSL, Android Studio, emuladores) é lido a cada N coletas.
const PROCS_EVERY: u32 = 2;
/// Amostras guardadas por gráfico (1 por segundo).
pub const HISTORY: usize = ui::SPARK_POINTS;
/// Desligando há mais que isso sem o WSL parar: desiste (volta ao normal).
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(20);
/// Ligando há mais que isso sem o WSL subir: desiste.
const START_TIMEOUT: Duration = Duration::from_secs(30);
/// VM no ar mas a distro não (ou distro WSL1, sem VM): reconsulta (`wsl --list --running`) no máximo a cada…
const DISTRO_RECHECK: Duration = Duration::from_secs(30);
/// WSL1 ligando/desligando: reconsulta mais rápido (não há VM para avisar).
const DISTRO_RECHECK_BUSY: Duration = Duration::from_secs(2);
/// Período da barra indeterminada.
const SPIN: f32 = 1.2;
/// Período do brilho do esqueleto.
const SHINE: f32 = 1.4;
/// Deslize do indicador do trilho.
const TAB_ANIM: Duration = Duration::from_millis(220);

/// Abas, na ordem do trilho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// Sistema + portas.
    #[default]
    General,
    /// WSL + Windows (ferramentas, variáveis).
    Dev,
    /// Containers.
    Docker,
    /// Pastas de projetos.
    Projects,
    /// Caches, Docker, emuladores e o Claude Code.
    Cleanup,
    /// Apps da barra e bandeja, processos e serviços (como o Gerenciador de Tarefas).
    Processes,
    /// Opções.
    Options,
}

const TABS: [Tab; 7] = [Tab::General, Tab::Dev, Tab::Projects, Tab::Docker, Tab::Processes, Tab::Cleanup, Tab::Options];
/// Itens de rodapé do trilho (nenhum: Opções fica junto dos outros).
const RAIL_FOOTER: usize = 0;
/// Número de abas.
pub const TAB_COUNT: usize = TABS.len();

/// Uma tela do roteiro de capturas: aba, com a sub-aba/lado quando há.
#[derive(Debug, Clone, Copy)]
enum Step {
    Tab(Tab),
    Dev(dev::Sub),
    Projects(projects::Side),
    Procs(procs::Sub),
}

impl Step {
    fn tab(self) -> Tab {
        match self {
            Self::Tab(t) => t,
            Self::Dev(_) => Tab::Dev,
            Self::Projects(_) => Tab::Projects,
            Self::Procs(_) => Tab::Processes,
        }
    }
}

/// Roteiro de capturas (`debug_step`): todas as abas e sub-abas, na ordem do trilho.
const STEPS: [Step; 11] = [
    Step::Tab(Tab::General),
    Step::Dev(dev::Sub::Wsl),
    Step::Dev(dev::Sub::Windows),
    Step::Projects(projects::Side::Wsl),
    Step::Projects(projects::Side::Windows),
    Step::Tab(Tab::Docker),
    Step::Procs(procs::Sub::Apps),
    Step::Procs(procs::Sub::Procs),
    Step::Procs(procs::Sub::Services),
    Step::Tab(Tab::Cleanup),
    Step::Tab(Tab::Options),
];

/// Mensagens do módulo.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Nova amostra.
    Sample(Sample),
    /// Quadro de animação.
    Frame(Instant),
    /// Trocar de aba.
    Tab(Tab),
    /// Abrir o terminal do WSL (`wsl -d <distro>`).
    Terminal,
    /// Abrir um atalho do cartão Windows (shell, Terminal, editor).
    Shortcut(dev::Shortcut),
    /// Ligar o WSL (abre o terminal da distro).
    StartWsl,
    /// Ambiente detectado (WSL, Docker, terminal, shells, agentes).
    Env(Box<frog_devland_env::Env>),
    /// Terminal/programa aberto (ou o erro, mostrado no painel do botão).
    Launched(Result<(), String>),
    /// "Revisar configuração" (Opções): o app abre o assistente; não chega ao `update`.
    OpenSetup,
    /// A distro configurada está rodando?
    Distro(bool),
    /// O `wsl` não respondeu a tempo: fica o que se sabia.
    DistroUnknown,
    /// Altura medida dos painéis e o esticão daquele quadro (DIPs): o que sobrar na ilha vai para o último painel.
    Measured(f32, f32),
    /// Começou a segurar "desligar/parar".
    HoldStart(Target),
    /// Soltou/saiu antes de completar: cancela.
    HoldEnd,
    /// Aba Docker.
    Docker(docker::Msg),
    /// Aba Android.
    Android(android::Msg),
    /// Aba Projetos.
    Projects(projects::Msg),
    /// Aba Desenvolvimento.
    Dev(dev::Msg),
    /// Aba Opções.
    Options(options::Msg),
    /// Aba Limpeza.
    Cleanup(cleanup::Msg),
    /// Aba Processos.
    Procs(procs::Msg),
    /// Portas TCP em escuta: (porta, pid, processo).
    Ports(Vec<Port>),
    /// Atualização do app: tratada pelo app, não chega ao `update`.
    Update(updates::Ask),
    /// Pedido ao Wooglet (Swamp Land): o app entrega o texto à ilha. Ex.: a Limpeza manda `/limpeza-pc`.
    AskWooglet(String),
}

/// Porta em escuta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// Porta.
    pub port: u16,
    /// Processo dono.
    pub pid: u32,
    /// Nome do processo (`wslrelay.exe` = vem do WSL).
    pub name: String,
}

/// Ação em curso no WSL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum WslOp {
    /// Nada.
    #[default]
    Idle,
    /// Terminal aberto para ligar, desde.
    Starting(Instant),
    /// `wsl --shutdown` enviado, desde.
    Stopping(Instant),
}

/// Anel fixo de amostras (0..1), sem alocar por coleta.
#[derive(Debug, Clone)]
struct Ring {
    v: [f32; HISTORY],
    head: usize,
    len: usize,
}

impl Default for Ring {
    fn default() -> Self {
        Self { v: [0.0; HISTORY], head: 0, len: 0 }
    }
}

impl Ring {
    fn push(&mut self, x: f32) {
        self.v[self.head] = x;
        self.head = (self.head + 1) % HISTORY;
        self.len = (self.len + 1).min(HISTORY);
    }

    /// Da mais antiga para a mais nova.
    fn ordered(&self) -> Vec<f32> {
        let start = (self.head + HISTORY - self.len) % HISTORY;
        (0..self.len).map(|i| self.v[(start + i) % HISTORY]).collect()
    }
}

/// Valores efetivos (config + o que a máquina tem), recalculados quando um dos dois muda (nunca na view).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Eff {
    /// O WSL está em uso (há distro e `[dev] wsl` não é `off`).
    pub wsl: bool,
    /// A distro efetiva é WSL1: sem `vmmemWSL`, "rodando" só pelo `wsl --list --running`.
    pub v1: bool,
    /// Onde está o Docker.
    pub docker: Backend,
    /// Como chamar o Docker (`None` = sem Docker).
    pub docker_cmd: Option<docker::Cmd>,
    /// Onde abrir terminais.
    pub terminal: Terminal,
    /// Atalhos do cartão Windows, na ordem.
    pub shortcuts: Vec<dev::Shortcut>,
    /// Editores desta máquina (o VS Code no caminho da config, se houver).
    pub editors: Vec<Editor>,
    /// O editor padrão: o da config, se existir, ou o 1º.
    pub editor: Option<Editor>,
}

/// `wt.exe` no lugar padrão (antes da detecção; não confere o disco).
fn default_wt() -> Option<PathBuf> {
    frog_devland_win::system::local_app_data().map(|d| d.join(r"Microsoft\WindowsApps\wt.exe"))
}

/// VS Code do usuário no lugar padrão (antes da detecção; não confere o disco).
fn default_vscode() -> Option<PathBuf> {
    frog_devland_win::system::local_app_data().map(|d| d.join(r"Programs\Microsoft VS Code\Code.exe"))
}

/// A config como vale nesta máquina e os valores efetivos. `env` = `None` antes da detecção: o WSL conta
/// como ligado (se não for `off`) e o Docker no WSL, como antes da v1.0, para a 1ª tela não piscar.
/// Na config devolvida: a distro efetiva (a configurada se existir, senão a padrão) e, sem WSL ou com os
/// dois lados na mesma pasta, o lado de projetos que não vale esvaziado. Sem I/O.
pub(crate) fn compute(raw: &Cfg, env: Option<&frog_devland_env::Env>) -> (Cfg, Eff) {
    let mut cfg = raw.clone();
    // Sem distro escrita, o WSL só entra depois da detecção (não há nome para o `wsl -d`).
    let wsl = env.map_or(raw.wsl != "off" && !raw.distro.is_empty(), |e| frog_devland_env::wsl_on(&raw.wsl, e.distros.len()));
    let mut v1 = false;
    if let Some(e) = env.filter(|_| wsl) {
        let chosen = e.distros.iter().find(|d| d.name.eq_ignore_ascii_case(&raw.distro)).or_else(|| e.default_distro().and_then(|n| e.distros.iter().find(|d| d.name == n)));
        if let Some(d) = chosen {
            cfg.distro = d.name.clone();
            v1 = d.version == 1;
        }
    }
    let docker = frog_devland_env::docker_backend(&raw.docker, env.and_then(|e| e.containers.as_ref()), wsl);
    let docker_cmd = match &docker {
        Backend::Windows(e, p) => Some(docker::Cmd::windows(*e, p.clone())),
        Backend::Wsl => actions::wsl_exe().and_then(|w| docker::Cmd::wsl(w, &cfg.distro)),
        Backend::Off => None,
    };
    let wt = env.map_or_else(default_wt, |e| e.wt.clone());
    let terminal = frog_devland_env::terminal(&raw.terminal, wt.as_deref());
    if !wsl {
        cfg.projects_wsl.clear();
        if projects::split_unc(&cfg.projects).is_some() {
            cfg.projects.clear();
        }
    }
    match projects::same_folder(&cfg.projects, &cfg.projects_wsl, &cfg.distro) {
        Some(projects::Side::Windows) => cfg.projects_wsl.clear(),
        Some(projects::Side::Wsl) => cfg.projects.clear(),
        None => {}
    }
    let wanted = EditorKind::from_key(&raw.editor);
    // Antes da detecção: o escolhido (só o nome importa) ou o VS Code, para o botão não aparecer depois.
    let mut editors = env.map_or_else(
        || vec![Editor { kind: wanted.unwrap_or(EditorKind::VsCode), exe: default_vscode().filter(|_| wanted.is_none_or(|w| w == EditorKind::VsCode)).unwrap_or_default() }],
        |e| e.editors.clone(),
    );
    if !raw.vscode.is_empty() {
        editors.retain(|e| e.kind != EditorKind::VsCode);
        editors.insert(0, Editor { kind: EditorKind::VsCode, exe: PathBuf::from(&raw.vscode) });
    }
    let editor = editors.iter().find(|e| Some(e.kind) == wanted).or_else(|| editors.first()).cloned();
    let has = |k: ShellKind| env.is_some_and(|e| e.shells.iter().any(|s| s.kind == k));
    let wt_on = matches!(terminal, Terminal::Wt(_));
    let mut shortcuts = Vec::new();
    // Git Bash só sem o MSYS2 (quem já usava um dos dois vê o mesmo de antes); o Cygwin soma.
    let msys = (wt_on && !raw.msys_profile.is_empty()) || has(ShellKind::Msys2);
    let unix = [(ShellKind::GitBash, !msys && has(ShellKind::GitBash)), (ShellKind::Msys2, msys), (ShellKind::Cygwin, has(ShellKind::Cygwin))];
    shortcuts.extend(unix.into_iter().filter(|(_, on)| *on).map(|(k, _)| dev::Shortcut::Shell(k)));
    // Com o WT, "Terminal" (o perfil padrão dele); sem, o 1º PowerShell num console.
    if wt_on {
        shortcuts.push(dev::Shortcut::Terminal);
    } else if let Some(k) = [ShellKind::Pwsh, ShellKind::WindowsPowerShell].into_iter().find(|k| has(*k)) {
        shortcuts.push(dev::Shortcut::Shell(k));
    }
    shortcuts.extend(editor.as_ref().map(|e| dev::Shortcut::Editor(e.kind)));
    (cfg, Eff { wsl, v1, docker, docker_cmd, terminal, shortcuts, editors, editor })
}

/// Quem está por trás de uma porta de repasse (`wslrelay`, `vmmemWSL`, `com.docker.backend`): o Docker
/// Desktop, o Podman ou o Rancher (`engine` = o motor do Windows em uso) ou o WSL. Puro.
pub(crate) fn port_owner(name: &str, engine: Option<&'static str>, wsl: bool) -> &'static str {
    engine.filter(|_| is_engine_relay(name) || !wsl).unwrap_or("WSL")
}

/// Estado da ilha.
#[derive(Debug)]
pub struct Nilo {
    /// `[dev]` efetivo (distro efetiva; lado de projetos que não vale esvaziado): ver [`compute`].
    cfg: Cfg,
    /// `[dev]` como está no arquivo (para saber o que mudou e para as Opções).
    raw: Cfg,
    /// Ambiente detectado (`None` = ainda não).
    env: Option<frog_devland_env::Env>,
    env_loading: bool,
    /// Valores efetivos.
    eff: Eff,
    /// Erro ao abrir um terminal/programa (até a próxima ação ou troca de aba).
    launch_error: Option<String>,
    /// A Swamp Land está no layout: a Limpeza pede ao Wooglet em vez de abrir o Windows Terminal.
    pub wooglet: bool,
    /// Atualização do app (preenchida pelo app).
    pub updates: updates::Updates,
    /// "WSL · <distro>" (montado na config, não por view).
    title: String,
    last: Option<Sample>,
    cpu: Ring,
    gpu: Ring,
    /// Origem das fases de animação.
    t0: Instant,
    /// Relógio das animações (último quadro/amostra).
    now: Instant,
    tab: Tab,
    /// Indicador de aba: posição de partida e início do deslize.
    tab_from: f32,
    tab_at: Option<Instant>,
    hold: Option<Hold>,
    wsl_op: WslOp,
    docker: docker::Docker,
    android: android::Android,
    projects: projects::Projects,
    dev: dev::Dev,
    options: options::Options,
    cleanup: cleanup::Cleanup,
    procs: procs::Procs,
    /// Portas em escuta (última leitura; `None` = ainda não lida).
    ports: Option<Vec<Port>>,
    /// Alguém vê a ilha (não coberta, tela acesa): sem isso, nada anima e o vigia do Docker cai.
    visible: bool,
    /// A distro configurada está rodando (`wsl --list --running`), não só a VM.
    distro_up: bool,
    /// Última consulta da distro (e se há uma em curso).
    distro_check: Option<Instant>,
    checking: bool,
    /// Última altura natural do conteúdo (sem o esticão).
    content_h: Option<f32>,
    /// DIPs a mais no último painel para ele terminar junto com o trilho (conteúdo mais baixo que o trilho).
    stretch: f32,
    /// Altura disponível para os painéis (DIP).
    avail: f32,
    /// Janelas que mostram a Dev.
    copies: usize,
    /// Largura da janela (DIP; 0 = desconhecida): grades viram 1 coluna em janela estreita.
    width: f32,
    /// Dados fixos (feature `fixture`): trocar de aba não lê o sistema nem relista janelas.
    frozen: bool,
}

impl Default for Nilo {
    fn default() -> Self {
        let now = Instant::now();
        let raw = Cfg::default();
        let (cfg, eff) = compute(&raw, None);
        Self {
            cfg,
            raw,
            env: None,
            env_loading: false,
            eff,
            launch_error: None,
            wooglet: false,
            updates: updates::Updates::default(),
            title: String::new(),
            last: None,
            cpu: Ring::default(),
            gpu: Ring::default(),
            t0: now,
            now,
            tab: Tab::General,
            tab_from: 0.0,
            tab_at: None,
            hold: None,
            wsl_op: WslOp::Idle,
            docker: docker::Docker::default(),
            android: android::Android::default(),
            projects: projects::Projects::default(),
            dev: dev::Dev::default(),
            options: options::Options::default(),
            cleanup: cleanup::Cleanup::default(),
            procs: procs::Procs::default(),
            ports: None,
            visible: true,
            distro_up: false,
            distro_check: None,
            checking: false,
            content_h: None,
            stretch: 0.0,
            avail: 0.0,
            copies: 1,
            width: 0.0,
            frozen: false,
        }
    }
}

/// Altura do trilho com a margem do topo (DIPs).
fn rail_total() -> f32 {
    kit::rail_height(TABS.len(), RAIL_FOOTER) + ui::PANEL_INSET + (ui::HEADER_H - ui::RAIL_ITEM) / 2.0
}

fn tab_index(t: Tab) -> usize {
    TABS.iter().position(|x| *x == t).unwrap_or(0)
}

impl Nilo {
    /// Distro do WSL que vale nesta máquina (a configurada se existir, senão a padrão; vazio sem WSL).
    pub fn distro(&self) -> &str {
        if self.eff.wsl { &self.cfg.distro } else { "" }
    }

    /// Nada de Android nesta máquina (já lido): os cartões dele saem da Dev e da Limpeza.
    pub(crate) fn no_android(&self) -> bool {
        self.android.env.as_ref().is_some_and(android::Env::absent)
    }

    /// Config nova (`ctx` = o que a aba Opções precisa da config do app); a tarefa relê o que mudou. Na 1ª
    /// vez também detecta o ambiente (fora da UI).
    pub fn configure(&mut self, cfg: &Cfg, ctx: Ctx) -> Task<Msg> {
        self.options.set_ctx(ctx);
        let agents = Task::batch([self.cleanup.configure(&cfg.claude).map(Msg::Cleanup), self.options.configure(&cfg.claude).map(Msg::Options)]);
        self.raw = cfg.clone();
        let derived = self.rederive();
        let detect = if self.env.is_none() { self.detect_env() } else { Task::none() };
        Task::batch([agents, derived, detect])
    }

    /// Detecta o ambiente numa thread curta (registro e disco).
    fn detect_env(&mut self) -> Task<Msg> {
        if self.env_loading || self.frozen {
            return Task::none();
        }
        self.env_loading = true;
        actions::bg(|| Msg::Env(Box::new(frog_devland_env::detect())))
    }

    /// Recalcula a config efetiva e os valores efetivos ([`compute`]) e aplica o que mudou: outra distro
    /// (reconfirma que roda; não liga nada), outras pastas, outro Docker.
    fn rederive(&mut self) -> Task<Msg> {
        actions::set_terminal_pref(&self.raw.terminal);
        let was = self.wsl_ready();
        let (cfg, eff) = compute(&self.raw, self.env.as_ref());
        let old = std::mem::replace(&mut self.cfg, cfg);
        let old_docker = std::mem::replace(&mut self.eff, eff).docker_cmd;
        let mut tasks = Vec::new();
        let folders = old.projects != self.cfg.projects || old.projects_wsl != self.cfg.projects_wsl || old.distro != self.cfg.distro;
        if folders {
            self.projects = projects::Projects::default();
        }
        if old.distro != self.cfg.distro {
            // Outra distro: só usa depois de confirmar que ela está rodando (não liga nada).
            self.distro_up = false;
            self.distro_check = None;
        }
        if old_docker != self.eff.docker_cmd {
            // Outro Docker: a lista e o uso são de outro motor.
            self.docker = docker::Docker::default();
            self.cleanup.docker_off();
            if self.hold.as_ref().is_some_and(|h| matches!(h.target, Target::Container(_) | Target::Project(_) | Target::Prune)) {
                self.hold = None;
            }
            if self.tab == Tab::Cleanup
                && let Some(c) = self.docker_cmd().cloned()
            {
                tasks.push(self.cleanup.ensure_docker(&c).map(Msg::Cleanup));
            }
        }
        self.title = format!("WSL · {}", self.cfg.distro);
        self.projects.fix_side(&self.cfg);
        tasks.push(self.ready_changed(was));
        if folders && self.tab == Tab::Projects {
            let ready = self.wsl_ready();
            tasks.push(self.projects.ensure(&self.cfg, ready).map(Msg::Projects));
        }
        Task::batch(tasks)
    }

    fn wsl(&self) -> Wsl {
        self.last.map(|s| s.wsl).unwrap_or_default()
    }

    /// A distro efetiva está no ar: a VM (`vmmemWSL`) no WSL2; no WSL1 (sem VM), a última consulta.
    fn wsl_running(&self) -> bool {
        self.eff.wsl && if self.eff.v1 { self.distro_up } else { self.wsl().running }
    }

    /// Estado do WSL para as telas (no WSL1 sem a memória da VM).
    pub(crate) fn wsl_state(&self) -> Wsl {
        Wsl { running: self.wsl_running(), mem: if self.eff.v1 { None } else { self.wsl().mem } }
    }

    /// VM e distro rodando e não desligando: pode chamar `wsl -d` e ler `\\wsl.localhost` sem religar nada.
    fn wsl_gate(&self) -> dev::WslGate {
        dev::WslGate { ready: self.wsl_ready(), running: self.wsl_running(), idle: self.wsl_op == WslOp::Idle }
    }

    fn wsl_ready(&self) -> bool {
        self.eff.wsl && self.distro_up && (self.eff.v1 || self.wsl().running) && !matches!(self.wsl_op, WslOp::Stopping(_))
    }

    /// Dá para chamar o Docker agora: o do Windows sempre (o `nerdctl` do Rancher, não com o WSL desligando); o do
    /// WSL só com ele pronto.
    fn docker_ready(&self) -> bool {
        self.eff.docker_cmd.as_ref().is_some_and(|c| {
            let leaving = c.engine == frog_devland_env::Engine::Nerdctl && matches!(self.wsl_op, WslOp::Stopping(_));
            if c.is_wsl() { self.wsl_ready() } else { !leaving }
        })
    }

    /// Como chamar o Docker agora (`None` = sem Docker ou WSL não pronto).
    fn docker_cmd(&self) -> Option<&docker::Cmd> {
        self.eff.docker_cmd.as_ref().filter(|_| self.docker_ready())
    }

    /// O Docker passa pelo WSL.
    fn docker_in_wsl(&self) -> bool {
        self.eff.docker_cmd.as_ref().is_some_and(docker::Cmd::is_wsl)
    }

    /// Motor do Windows parado ou ausente: o vigia fica parado até o "Tentar de novo", abrir a aba
    /// Docker ou redetectar o ambiente (voltar a ficar visível não chama o `docker` de novo).
    fn docker_parked(&self) -> bool {
        !self.docker_in_wsl() && matches!(self.docker.state, docker::State::Failed(docker::Error::Down | docker::Error::Missing))
    }

    /// Tira o vigia do Docker do Windows da espera (ver [`Nilo::docker_parked`]).
    fn unpark_docker(&mut self) {
        if self.docker_parked() {
            self.docker.update(docker::Msg::Retry);
        }
    }

    /// Nome do motor do Windows em uso (`None` = nenhum, ou o Docker do WSL).
    fn windows_engine(&self) -> Option<&'static str> {
        if let Backend::Windows(e, _) = &self.eff.docker { Some(e.name()) } else { None }
    }

    /// Nome do motor de containers em uso.
    fn engine_name(&self) -> &'static str {
        self.eff.docker_cmd.as_ref().map_or("Docker", |c| c.engine.name())
    }

    /// Há Podman ou nerdctl no Windows (que o `auto` só usa sem WSL).
    fn windows_other_engine(&self) -> bool {
        self.env.as_ref().and_then(|e| e.containers.as_ref()).is_some_and(|(e, _)| *e != frog_devland_env::Engine::Docker)
    }

    /// Nome do editor padrão (dicas dos botões).
    fn editor_name(&self) -> &'static str {
        self.eff.editor.as_ref().map_or("VS Code", |e| e.kind.name())
    }

    /// Com o que a aba Projetos abre as pastas.
    fn openers(&self) -> projects::Openers {
        let shell = self.env.as_ref().and_then(|e| e.shells.iter().find(|s| matches!(s.kind, ShellKind::Pwsh | ShellKind::WindowsPowerShell))).map(|s| s.exe.clone());
        projects::Openers { term: self.eff.terminal.clone(), shell, editor: self.eff.editor.clone() }
    }

    /// `exe` do shell detectado `k`.
    fn shell_exe(&self, k: ShellKind) -> Option<PathBuf> {
        self.env.as_ref()?.shells.iter().find(|s| s.kind == k).map(|s| s.exe.clone())
    }

    /// Terminal da distro, com o resultado em `Launched`: com o WT e o perfil do WSL, só o perfil (como antes
    /// da v1.0); sem um dos dois, `wsl -d <distro> --cd ~`.
    fn open_wsl(&mut self) -> Task<Msg> {
        self.launch_error = None;
        let term = self.eff.terminal.clone();
        if matches!(term, Terminal::Wt(_)) && !self.cfg.terminal_profile.is_empty() {
            let r = actions::Run { profile: self.cfg.terminal_profile.clone(), ..actions::Run::default() };
            return actions::bg(move || Msg::Launched(actions::open_terminal(&term, &r)));
        }
        match actions::wsl_exe().and_then(|w| actions::wsl_run(&w, &self.cfg.distro, None, &self.cfg.terminal_profile)) {
            Some(r) => actions::bg(move || Msg::Launched(actions::open_terminal(&term, &r))),
            None => Task::done(Msg::Launched(Err(t!("distro inválida", "invalid distro").into()))),
        }
    }

    /// Abre um atalho do cartão Windows, com o resultado em `Launched`.
    fn open_shortcut(&mut self, s: dev::Shortcut) -> Task<Msg> {
        use actions::{Run, open_exe, open_terminal};
        self.launch_error = None;
        let term = self.eff.terminal.clone();
        let missing = |n: &str| Err::<(), String>(fmt(t!("{} não encontrado", "{} not found"), &[&n]));
        let job: Box<dyn FnOnce() -> Result<(), String> + Send> = match s {
            dev::Shortcut::Editor(k) => match self.eff.editor.clone() {
                Some(e) => Box::new(move || open_exe(&e.exe, Vec::new())),
                None => Box::new(move || missing(k.name())),
            },
            // Perfil padrão do WT.
            dev::Shortcut::Terminal => Box::new(move || open_terminal(&term, &Run::default())),
            dev::Shortcut::Shell(ShellKind::Msys2) if matches!(term, Terminal::Wt(_)) && !self.cfg.msys_profile.is_empty() => {
                let r = Run { profile: self.cfg.msys_profile.clone(), ..Run::default() };
                Box::new(move || open_terminal(&term, &r))
            }
            dev::Shortcut::Shell(ShellKind::Msys2) => match self.shell_exe(ShellKind::Msys2) {
                Some(m) => Box::new(move || actions::open_mintty(&m, false)),
                None => Box::new(move || missing("MSYS2")),
            },
            dev::Shortcut::Shell(ShellKind::Cygwin) => match self.shell_exe(ShellKind::Cygwin) {
                Some(m) => Box::new(move || actions::open_mintty(&m, true)),
                None => Box::new(move || missing("Cygwin")),
            },
            // O Git Bash abre a própria janela.
            dev::Shortcut::Shell(ShellKind::GitBash) => match self.shell_exe(ShellKind::GitBash) {
                Some(g) => Box::new(move || open_exe(&g, vec!["--cd-to-home".into()])),
                None => Box::new(move || missing("Git Bash")),
            },
            dev::Shortcut::Shell(k @ (ShellKind::Pwsh | ShellKind::WindowsPowerShell)) => match self.shell_exe(k) {
                Some(exe) => {
                    let r = Run { exe: Some(exe), dir: frog_devland_win::system::user_profile().map(std::path::Path::to_path_buf), ..Run::default() };
                    Box::new(move || open_terminal(&term, &r))
                }
                None => Box::new(move || missing("PowerShell")),
            },
        };
        actions::bg(move || Msg::Launched(job()))
    }

    /// Tamanho atual da área da ilha (DIP): largura da janela e altura disponível para os painéis.
    pub fn set_size(&mut self, w: f32, h: f32) {
        self.width = w;
        self.avail = h;
        self.fill();
    }

    /// Quantas janelas mostram a Dev (`monitor = "all"`).
    pub fn set_copies(&mut self, n: usize) {
        self.copies = n;
        self.fill();
    }

    /// O último painel estica até o fim da ilha (no mínimo, até a base do trilho).
    /// Com a Dev em mais de um monitor não estica: o estado é um só e as medidas das janelas brigariam.
    fn fill(&mut self) {
        self.stretch = self.content_h.filter(|_| self.copies <= 1).map_or(0.0, |h| (self.avail.max(rail_total()) - h).max(0.0));
    }

    /// Ilha visível ou não (coberta, tela apagada): invisível, nada anima e o vigia do Docker cai.
    pub fn set_visible(&mut self, v: bool) {
        self.visible = v;
        if !v {
            self.hold = None;
            self.procs.typing = false;
            self.tab_at = None;
        }
    }

    fn check_distro(&mut self, now: Instant) -> Task<Msg> {
        self.checking = true;
        self.distro_check = Some(now);
        let d = self.cfg.distro.clone();
        actions::bg(move || actions::distro_running_checked(&d).map_or(Msg::DistroUnknown, Msg::Distro))
    }

    /// Efeitos de virar "pronto" (Docker do WSL do zero, pastas do WSL) ou deixar de ser.
    fn ready_changed(&mut self, was: bool) -> Task<Msg> {
        let ready = self.wsl_ready();
        let in_wsl = self.docker_in_wsl();
        if ready && !was {
            if in_wsl {
                self.docker.reset();
            }
            return match self.tab {
                Tab::Projects => self.projects.ensure(&self.cfg, true).map(Msg::Projects),
                Tab::Dev => self.dev.ensure(&self.cfg.distro, self.eff.wsl, true).map(Msg::Dev),
                Tab::Cleanup => match self.docker_cmd().cloned().filter(|_| in_wsl) {
                    Some(c) => self.cleanup.ensure_docker(&c).map(Msg::Cleanup),
                    None => Task::none(),
                },
                _ => Task::none(),
            };
        }
        if !ready && was {
            self.projects.wsl_off(&self.cfg);
            if in_wsl {
                self.cleanup.docker_off();
                if self.hold.as_ref().is_some_and(|h| matches!(h.target, Target::Prune | Target::Container(_) | Target::Project(_))) {
                    self.hold = None;
                }
            }
        }
        Task::none()
    }

    /// Mede os emuladores na aba Limpeza (depois que o Android leu os AVDs).
    fn cleanup_avds(&mut self) -> Task<Msg> {
        if !self.cleanup.wants_avds() {
            return Task::none();
        }
        let Some(Ok(v)) = self.android.env.as_ref().map(|e| e.avds.as_ref()) else { return Task::none() };
        let list = v.iter().map(|a| (a.name.clone(), a.dir.clone())).collect();
        self.cleanup.ensure_avds(list, android::avd_home()).map(Msg::Cleanup)
    }

    /// Pasta `.avd` do AVD `name`.
    fn avd_dir(&self, name: &str) -> Option<std::path::PathBuf> {
        self.android.env.as_ref()?.avds.as_ref().ok()?.iter().find(|a| a.name == name).map(|a| a.dir.clone())
    }

    /// Fase (0..1) de um ciclo de `period` segundos.
    fn phase(&self, period: f32) -> f32 {
        (self.now.saturating_duration_since(self.t0).as_secs_f32() / period).fract()
    }

    /// Posição (animada) do indicador de aba.
    fn tab_pos(&self) -> f32 {
        let to = tab_index(self.tab) as f32;
        let Some(at) = self.tab_at else { return to };
        let t = (self.now.saturating_duration_since(at).as_secs_f32() / TAB_ANIM.as_secs_f32()).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - t).powi(3);
        self.tab_from + (to - self.tab_from) * e
    }

    /// Algo visível está animando (só então há quadros).
    fn animating(&self) -> bool {
        let wsl_busy = self.wsl_op != WslOp::Idle;
        self.hold.is_some()
            || self.tab_at.is_some()
            || match self.tab {
                Tab::General => self.updates.state == updates::State::Restarting,
                Tab::Dev => wsl_busy || self.dev.busy() || ((self.dev.sub == dev::Sub::Windows || !self.eff.wsl) && self.android.busy()),
                Tab::Options => self.options.saving,
                Tab::Cleanup => self.cleanup.busy() || self.android.loading(),
                Tab::Docker => (self.docker_in_wsl() && wsl_busy) || (self.docker_ready() && self.docker.busy()),
                Tab::Projects => self.projects.busy() || (projects::needs_wsl(&self.cfg, self.projects.side) && wsl_busy),
                Tab::Processes => self.procs.busy(),
            }
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        // Dados fixos (capturas): só medidas e quadros passam; nenhum clique age no sistema de verdade.
        if self.frozen && !matches!(msg, Msg::Measured(..) | Msg::Frame(_)) {
            return Task::none();
        }
        match msg {
            Msg::Sample(s) => return self.on_sample(s),
            Msg::Frame(at) => return self.on_frame(at),
            Msg::Tab(t) if t != self.tab => {
                let now = Instant::now();
                self.now = now;
                self.tab_from = self.tab_pos();
                self.tab_at = Some(now);
                self.tab = t;
                self.procs.typing = false;
                self.hold = None;
                self.launch_error = None;
                let ready = self.wsl_ready();
                return match t {
                    Tab::Projects => self.projects.ensure(&self.cfg, ready).map(Msg::Projects),
                    // Desenvolvimento lê o lado WSL e o Windows (inclui os AVDs do Android).
                    Tab::Dev => Task::batch([self.dev.ensure(&self.cfg.distro, self.eff.wsl, ready).map(Msg::Dev), self.android.ensure(&self.cfg).map(Msg::Android)]),
                    // Opções também redetectam o ambiente (instalou o WT, o Docker, uma distro…).
                    Tab::Options => {
                        let detect = self.detect_env();
                        Task::batch([self.options.ensure(&self.raw.claude).map(Msg::Options), detect])
                    }
                    Tab::Cleanup => {
                        let docker = match self.docker_cmd().cloned() {
                            Some(c) => self.cleanup.ensure_docker(&c).map(Msg::Cleanup),
                            None => Task::none(),
                        };
                        Task::batch([self.cleanup.ensure().map(Msg::Cleanup), self.android.ensure(&self.cfg).map(Msg::Android), self.cleanup_avds(), docker])
                    }
                    Tab::Processes => self.procs.ensure().map(Msg::Procs),
                    Tab::Docker => {
                        self.unpark_docker();
                        Task::none()
                    }
                    Tab::General => Task::none(),
                };
            }
            Msg::Tab(_) => {}
            Msg::Measured(h, stretch) => {
                // A medida inclui o esticão do último painel naquele quadro: tira-o para ter a altura natural.
                self.content_h = Some((h - stretch).max(0.0));
                self.fill();
            }
            Msg::Terminal if self.eff.wsl => return self.open_wsl(),
            Msg::Terminal => {}
            Msg::Shortcut(s) => return self.open_shortcut(s),
            Msg::Distro(up) => {
                let (was, was_running) = (self.wsl_ready(), self.wsl_running());
                self.checking = false;
                self.distro_up = up && self.eff.wsl && (self.eff.v1 || self.wsl().running);
                // WSL1 (sem VM): o "desligou" vem daqui.
                if self.eff.v1 && was_running && !self.wsl_running() && !matches!(self.wsl_op, WslOp::Stopping(_)) {
                    self.notify(t!("WSL desligado", "WSL turned off"), fmt(t!("A distro {} parou.", "The {} distro stopped."), &[&self.cfg.distro]));
                }
                return self.ready_changed(was);
            }
            Msg::DistroUnknown => self.checking = false,
            // Só com o ambiente lido (numa máquina sem WSL, o `wsl.exe` ofereceria instalar).
            Msg::StartWsl => {
                if self.eff.wsl && self.env.is_some() && !self.wsl_ready() && self.wsl_op == WslOp::Idle {
                    self.wsl_op = WslOp::Starting(Instant::now());
                    // WSL1: confere já no próximo tick.
                    self.distro_check = None;
                    return self.open_wsl();
                }
            }
            Msg::Env(e) => {
                self.env_loading = false;
                self.options.distros = e.distros.iter().map(|d| d.name.clone()).collect();
                self.env = Some(*e);
                // Redetectou (o motor pode ter aberto): o do Windows parado tenta de novo.
                self.unpark_docker();
                return self.rederive();
            }
            Msg::Launched(r) => {
                // Não abriu: "Ligando…" não vai acontecer.
                if r.is_err() && matches!(self.wsl_op, WslOp::Starting(_)) {
                    self.wsl_op = WslOp::Idle;
                }
                self.launch_error = r.err().map(|e| e.chars().filter(|c| !c.is_control()).take(160).collect());
            }
            // O app intercepta antes (abre o assistente).
            Msg::OpenSetup | Msg::Update(_) => {}
            Msg::HoldStart(t) if self.hold.is_none() && self.can_hold(&t) => {
                let now = Instant::now();
                self.now = now;
                self.hold = Some(Hold::new(t, now));
            }
            Msg::HoldStart(_) => {}
            Msg::HoldEnd => self.hold = None,
            Msg::Docker(m) => {
                // Ações só com o Docker à mão (no WSL, pronto: senão `wsl -d` religaria a distro).
                match &m {
                    docker::Msg::Act(a, id) if self.docker_ready() => {
                        let Some(cmd) = self.docker_cmd().cloned() else { return Task::none() };
                        match a {
                            docker::Action::Start => actions::docker_container(&cmd, "start", id),
                            docker::Action::Restart => actions::docker_container(&cmd, "restart", id),
                            docker::Action::Logs => {
                                if let docker::State::Ready(v) = &self.docker.state
                                    && let Some(c) = v.iter().find(|c| &c.id == id)
                                {
                                    self.launch_error = None;
                                    let (term, id, name) = (self.eff.terminal.clone(), id.clone(), c.name.clone());
                                    return actions::bg(move || Msg::Launched(actions::docker_logs(&term, &cmd, &id, &name)));
                                }
                            }
                        }
                        return Task::none();
                    }
                    docker::Msg::StartProject(p) if self.docker_ready() => {
                        if let Some(cmd) = self.docker_cmd() {
                            actions::compose(cmd, p, "start");
                        }
                        return Task::none();
                    }
                    docker::Msg::Act(..) | docker::Msg::StartProject(_) => return Task::none(),
                    _ => {}
                }
                // O `docker events` do WSL morreu: pode ter sido a distro; confirma no próximo tick.
                if matches!(m, docker::Msg::Ended) && self.docker_in_wsl() {
                    let was = self.wsl_ready();
                    self.distro_up = false;
                    self.distro_check = None;
                    self.docker.update(m);
                    return self.ready_changed(was);
                }
                // Notificação: container que estava rodando e parou sem ser pela ilha (caiu).
                let listing = matches!(m, docker::Msg::Listed(Ok(_)));
                let before: Option<Vec<(String, String)>> = match &self.docker.state {
                    docker::State::Ready(v) if listing => Some(v.iter().filter(|c| c.running()).map(|c| (c.id.clone(), c.name.clone())).collect()),
                    _ => None,
                };
                let ours: Vec<String> = if listing { self.docker.stopping.iter().map(|(id, _)| id.clone()).collect() } else { Vec::new() };
                self.docker.update(m);
                if let (Some(before), docker::State::Ready(now)) = (before, &self.docker.state) {
                    // Um aviso só por relistagem (um `compose down` não vira uma rajada de notificações).
                    let fell: Vec<String> = before.into_iter().filter(|(id, _)| !ours.contains(id) && !now.iter().any(|c| &c.id == id && c.running())).map(|(_, n)| n).collect();
                    match fell.len() {
                        0 => {}
                        1 => self.notify(t!("Container parou", "Container stopped"), fmt(t!("{} não está mais rodando.", "{} is no longer running."), &[&fell[0]])),
                        n => self.notify(t!("Containers pararam", "Containers stopped"), fmt(t!("{} pararam: {}.", "{} stopped: {}."), &[&n, &fell.join(", ")])),
                    }
                }
            }
            Msg::Android(m) => {
                // Notificação: emulador que terminou o boot.
                // Só os que estavam iniciando (não avisa dos que já estavam ligados quando a ilha abriu).
                let waiting: Vec<String> = self
                    .android
                    .running
                    .iter()
                    .filter(|r| !r.booted)
                    .map(|r| r.name.clone())
                    .chain(self.android.ops.iter().filter(|(_, op, _)| *op == android::Op::Starting).map(|(n, ..)| n.clone()))
                    .collect();
                let t = self.android.update(m, &self.cfg).map(Msg::Android);
                let ready: Vec<String> = self.android.running.iter().filter(|r| r.booted && waiting.contains(&r.name)).map(|r| r.name.clone()).collect();
                for n in ready {
                    self.notify(t!("Emulador pronto", "Emulator ready"), fmt(t!("{} terminou de iniciar.", "{} finished starting."), &[&if n.is_empty() { t!("O emulador", "The emulator") } else { n.as_str() }]));
                }
                if self.tab == Tab::Cleanup {
                    return Task::batch([t, self.cleanup_avds()]);
                }
                return t;
            }
            Msg::Projects(m) => {
                let (ready, o) = (self.wsl_ready(), self.openers());
                return self.projects.update(m, &self.cfg, ready, &o).map(Msg::Projects);
            }
            Msg::Dev(m) => {
                let g = self.wsl_gate();
                return self.dev.update(m, &self.cfg.distro, self.eff.wsl, g).map(Msg::Dev);
            }
            Msg::Options(m) => {
                let ready = self.wsl_ready();
                return self.options.update(m, &self.raw, &self.cfg.distro, ready).map(Msg::Options);
            }
            Msg::Cleanup(m) if wooglet_handoff(self.wooglet, &m).is_some() => return Task::done(Msg::AskWooglet(wooglet_handoff(true, &m).unwrap_or_default().into())),
            Msg::Cleanup(m) => {
                let (cmd, term) = (self.docker_cmd().cloned(), self.eff.terminal.clone());
                let refresh = matches!(m, cleanup::Msg::Refresh | cleanup::Msg::Done(_));
                let t = self.cleanup.update(m, cmd.as_ref(), &term).map(Msg::Cleanup);
                // ↻ e fim de ação também releem os emuladores (o Android relê a lista; os tamanhos vêm depois).
                return if refresh { Task::batch([t, self.cleanup_avds()]) } else { t };
            }
            Msg::Procs(m) => return self.procs.update(m, self.options.ctx.mode).map(Msg::Procs),
            Msg::Ports(p) => self.ports = Some(p),
            // O app intercepta antes; sem a Swamp Land não chega aqui.
            Msg::AskWooglet(_) => {}
        }
        Task::none()
    }

    /// Janelas de topo mudaram (`winevents::Event::Windows`): relista os apps da barra.
    pub fn windows_changed(&mut self) -> Task<Msg> {
        if self.frozen {
            return Task::none();
        }
        self.procs.update(procs::Msg::WindowsChanged, self.options.ctx.mode).map(Msg::Procs)
    }

    /// Notificação do Windows, se ligada nas opções.
    fn notify(&self, title: &str, body: String) {
        if self.cfg.notify {
            actions::toast(title.to_owned(), body);
        }
    }

    fn can_hold(&self, t: &Target) -> bool {
        match t {
            // Não desliga no meio de um `fstrim`.
            Target::Wsl => self.wsl_running() && self.wsl_op == WslOp::Idle && self.dev.compacting.is_none(),
            Target::Container(id) => self.docker_ready() && !self.docker.stopping.iter().any(|(x, _)| x == id),
            Target::Project(p) => self.docker_ready() && actions::valid_project(p),
            Target::Process(pid) => self.ports.as_ref().is_some_and(|v| v.iter().any(|p| p.pid == *pid && !is_wsl_port(p))),
            Target::Emulator(serial) => self.android.running.iter().any(|r| r.serial.as_deref() == Some(serial.as_str()) && r.booted && self.android.op(&r.name).is_none()),
            Target::Caches => self.cleanup.job.is_none(),
            // Só depois de medido: a medição em curso traria de volta o tamanho de antes.
            Target::Pack(i) => self.cleanup.job.is_none() && self.cleanup.packs.as_ref().is_some_and(|v| v.iter().any(|(x, b)| x == i && b.is_some())),
            Target::Prune => self.cleanup.job.is_none() && self.docker_ready() && matches!(self.cleanup.docker, Some(Ok(_))),
            Target::Wipe(n) => self.cleanup.job.is_none() && self.avd_dir(n).is_some() && !self.android.running.iter().any(|r| &r.name == n) && self.android.op(n).is_none(),
            Target::Group(n) => self.procs.find(n).is_some() && !procs::is_critical(n),
            Target::Service(n) => self.procs.can_stop_service(n),
        }
    }

    fn on_sample(&mut self, s: Sample) -> Task<Msg> {
        let (was, was_running) = (self.wsl_ready(), self.wsl_running());
        let now = Instant::now();
        self.now = now;
        self.cpu.push(s.cpu);
        if let Some(g) = s.gpu {
            self.gpu.push(g);
        }
        let age = |t: Instant| now.saturating_duration_since(t);
        self.last = Some(s);
        let mut tasks = Vec::new();
        if !self.eff.wsl {
            // Sem WSL: nada dele (nem consulta, nem aviso).
            (self.distro_up, self.distro_check, self.wsl_op) = (false, None, WslOp::Idle);
        } else {
            let running = self.wsl_running();
            // Notificação: o WSL desligou sem ser pela ilha (ociosidade, `wsl --shutdown` em outro lugar).
            if !self.eff.v1 && was_running && !running && !matches!(self.wsl_op, WslOp::Stopping(_)) {
                self.notify(t!("WSL desligado", "WSL turned off"), fmt(t!("A VM do WSL ({}) parou.", "The WSL VM ({}) stopped."), &[&self.cfg.distro]));
            }
            self.wsl_op = match self.wsl_op {
                WslOp::Stopping(t) if !running || age(t) > SHUTDOWN_TIMEOUT => WslOp::Idle,
                WslOp::Starting(t) if running || age(t) > START_TIMEOUT => WslOp::Idle,
                op => op,
            };
            if !running && self.hold.as_ref().is_some_and(|h| h.target == Target::Wsl) {
                self.hold = None;
            }
            // Antes de ler o ambiente, nenhum comando do WSL (numa máquina sem WSL, o `wsl.exe` ofereceria instalar).
            let detected = self.env.is_some();
            if self.eff.v1 {
                // WSL1 não tem VM: o estado vem só do `wsl --list --running` (mais amiúde ligando/desligando).
                let every = if self.wsl_op == WslOp::Idle { DISTRO_RECHECK } else { DISTRO_RECHECK_BUSY };
                if detected && !self.checking && self.distro_check.is_none_or(|t| age(t) >= every) {
                    tasks.push(self.check_distro(now));
                }
            } else if !s.wsl.running {
                self.distro_up = false;
                self.distro_check = None;
            } else if detected && !self.distro_up && !self.checking && self.distro_check.is_none_or(|t| age(t) >= DISTRO_RECHECK) {
                // VM no ar: confirma a distro (a VM pode ser só de outra distro; `wsl -d` ligaria a nossa).
                tasks.push(self.check_distro(now));
            }
        }
        tasks.push(self.ready_changed(was));
        self.docker.expire(now);
        tasks.push(self.android.on_sample(&s.apps, now).map(Msg::Android));
        Task::batch(tasks)
    }

    fn on_frame(&mut self, at: Instant) -> Task<Msg> {
        self.now = at;
        if self.tab_at.is_some_and(|t| at.saturating_duration_since(t) >= TAB_ANIM) {
            self.tab_at = None;
        }
        let Some(h) = self.hold.as_mut() else { return Task::none() };
        if !h.advance(at) {
            return Task::none();
        }
        let target = h.target.clone();
        self.hold = None;
        match target {
            Target::Wsl => {
                // Sai do "pronto" já: o vigia do Docker cai antes do `wsl --shutdown` terminar.
                self.wsl_op = WslOp::Stopping(at);
                // WSL1: reconsulta já (não há VM para avisar que parou).
                self.distro_check = None;
                actions::shutdown_wsl();
            }
            Target::Container(id) => {
                if let Some(cmd) = self.docker_cmd().cloned() {
                    actions::docker_stop(&cmd, &id);
                    self.docker.stop(id, at);
                }
            }
            Target::Project(p) => {
                if let Some(cmd) = self.docker_cmd() {
                    actions::compose(cmd, &p, "stop");
                }
            }
            Target::Process(pid) => {
                if let Some(p) = self.ports.as_ref().and_then(|v| v.iter().find(|p| p.pid == pid)) {
                    actions::kill(pid, p.name.clone());
                }
                // Sai da lista já; a próxima leitura confirma.
                if let Some(v) = self.ports.as_mut() {
                    v.retain(|p| p.pid != pid);
                }
            }
            Target::Emulator(serial) => {
                if let Some(sdk) = android::sdk_dir(&self.cfg.android_sdk) {
                    actions::emulator_kill(&sdk, &serial);
                    self.android.stopping(&serial, at);
                }
            }
            Target::Group(n) => {
                // Confere de novo (crítico nunca); sai da lista já, a próxima amostra confirma.
                if !procs::is_critical(&n)
                    && let Some(pids) = self.procs.find(&n).map(|g| g.pids.clone())
                {
                    self.procs.drop_group(&n);
                    return actions::kill_all(pids, n).map(|d| Msg::Procs(procs::Msg::Killed(d)));
                }
            }
            Target::Service(n) => {
                if self.procs.can_stop_service(&n) {
                    return self.procs.service_action(n, false).map(Msg::Procs);
                }
            }
            Target::Pack(i) => return self.cleanup.run(cleanup::Job::Pack(i), None, None).map(Msg::Cleanup),
            Target::Caches => return self.cleanup.run(cleanup::Job::Caches, None, None).map(Msg::Cleanup),
            Target::Prune => {
                if let Some(cmd) = self.docker_cmd().cloned() {
                    return self.cleanup.run(cleanup::Job::Prune, Some(cmd), None).map(Msg::Cleanup);
                }
            }
            Target::Wipe(n) => {
                // Confere de novo: o emulador pode ter ligado durante o segurar.
                if !self.android.running.iter().any(|r| r.name == n) {
                    let dir = self.avd_dir(&n).map(|d| (d, android::avd_home()));
                    return self.cleanup.run(cleanup::Job::Wipe(n), None, dir).map(Msg::Cleanup);
                }
            }
        }
        Task::none()
    }

    /// Coleta (pausável, [`set_paused`]), quadros só enquanto anima e vigia do Docker com o WSL pronto.
    pub fn subscription(&self) -> Subscription<Msg> {
        // A coleta só lê portas com a aba Geral à vista (o cartão Portas).
        PORTS_WANTED.store(self.visible && self.tab == Tab::General, std::sync::atomic::Ordering::Relaxed);
        // Processos só com a sub-aba à vista; janelas (por evento) só com Apps à vista.
        let procs_tab = self.visible && self.tab == Tab::Processes;
        PROCS_WANTED.store(procs_tab && self.procs.sub == procs::Sub::Procs, std::sync::atomic::Ordering::Relaxed);
        SERVICES_WANTED.store(procs_tab && self.procs.sub == procs::Sub::Services, std::sync::atomic::Ordering::Relaxed);
        frog_devland_win::winevents::watch_windows(procs_tab && self.procs.sub == procs::Sub::Apps);
        WSL_READY.store(self.wsl_ready(), std::sync::atomic::Ordering::SeqCst);
        // 60 fps só no deslize e no segurar; barras/esqueletos (às vezes por minutos) a 15.
        let fps: u32 = if self.hold.is_some() || self.tab_at.is_some() { 60 } else { 15 };
        Subscription::batch([
            Subscription::run(samples),
            if self.visible && self.animating() { Subscription::run_with(fps, clock) } else { Subscription::none() },
            // Coberta: o vigia cai (o WSL pode desligar por ociosidade); ao voltar, relista (menos o do
            // Windows parado: espera o "Tentar de novo", a aba Docker ou a redetecção).
            match self.docker_cmd().filter(|_| self.visible && !self.docker_parked()) {
                Some(c) => self.docker.subscription(c).map(Msg::Docker),
                None => Subscription::none(),
            },
            // Digitando: Esc devolve o teclado (o campo captura o Esc, então ouve mesmo capturado).
            if self.keyboard_wanted() { iced::event::listen_with(escape) } else { Subscription::none() },
        ])
    }

    /// A ilha quer o teclado agora (caixa de pesquisa ativa): o app tira o `NOACTIVATE` enquanto isso.
    pub fn keyboard_wanted(&self) -> bool {
        self.visible && self.tab == Tab::Processes && self.procs.typing
    }

    /// O app perdeu o foco (clique fora): encerra a pesquisa.
    pub fn keyboard_lost(&mut self) {
        self.procs.typing = false;
    }

    /// Telas do roteiro de capturas (abas e sub-abas).
    pub fn debug_steps(&self) -> usize {
        STEPS.len()
    }

    /// Vai direto (sem deslize nem "segurar") para a tela `i` do roteiro. Com dados fixos, só troca a
    /// aba; sem eles, lê o que a aba pede, como um clique.
    pub fn debug_step(&mut self, i: usize) -> Task<Msg> {
        let step = STEPS[i.min(STEPS.len() - 1)];
        let t = if self.frozen {
            match step {
                Step::Tab(_) => {}
                Step::Dev(s) => self.dev.sub = s,
                Step::Projects(s) => self.projects.side = s,
                Step::Procs(s) => self.procs.sub = s,
            }
            self.tab = step.tab();
            Task::none()
        } else {
            // Sub-aba antes da aba: a leitura ao abrir já vale para ela.
            let sub = match step {
                Step::Tab(_) => Task::none(),
                Step::Dev(s) => self.update(Msg::Dev(dev::Msg::Sub(s))),
                Step::Projects(s) => self.update(Msg::Projects(projects::Msg::Side(s))),
                Step::Procs(s) => self.update(Msg::Procs(procs::Msg::Sub(s))),
            };
            Task::batch([sub, self.update(Msg::Tab(step.tab()))])
        };
        self.tab_at = None;
        self.hold = None;
        self.procs.typing = false;
        t
    }

    /// Conteúdo (a raiz é do app): trilho + painéis da aba atual; a coluna é medida (`Msg::Measured`).
    pub fn view(&self, l: &Look) -> Element<'_, Msg> {
        let docker = match (self.eff.docker_cmd.is_some(), self.docker_ready(), self.docker.count()) {
            (false, ..) => Badge::None,
            (_, false, _) => Badge::Dot(l.text_tertiary()),
            // Só a bolinha: o número tapava o ícone e já está no cabeçalho da aba ("5 ativos").
            (_, true, Some(n)) if n > 0 => Badge::Dot(l.accent),
            _ => Badge::None,
        };
        // Desenvolvimento: ponto de destaque com o WSL ou um emulador ligado.
        let dev = if self.wsl_running() || self.android.on() > 0 { Badge::Dot(l.accent) } else { Badge::None };
        let items = [
            (icons::HOME, t!("Geral", "General"), Badge::None),
            (icons::CODE, t!("Desenvolvimento", "Development"), dev),
            (icons::LIBRARY, t!("Projetos", "Projects"), Badge::None),
            (icons::PACKAGE, "Docker", docker),
            (icons::CHIP, t!("Processos", "Processes"), Badge::None),
            (icons::DELETE, t!("Limpeza", "Cleanup"), Badge::None),
            (icons::SETTINGS, t!("Opções", "Options"), Badge::None),
        ];
        let rail = kit::rail(l, &items, RAIL_FOOTER, tab_index(self.tab), self.tab_pos(), |i| Msg::Tab(TABS[i]));
        let panels = match self.tab {
            Tab::General => self.general(l),
            Tab::Dev => self.dev_view(l),
            Tab::Options => self.options_view(l),
            Tab::Docker => self.docker_view(l),
            Tab::Projects => self.projects_view(l),
            Tab::Cleanup => self.cleanup_view(l),
            Tab::Processes => self.procs_view(l),
        };
        // A coluna mede a própria altura (dentro da rolagem, sem teto): o que sobrar na ilha vai para o esticão.
        let stretch = self.stretch;
        let col = Column::with_children(panels).spacing(ui::GAP).width(Length::Fill);
        let body = kit::scroll(l, sensor(col).on_resize(move |s: iced::Size| Msg::Measured(s.height, stretch)));
        Row::new().push(rail).push(body).spacing(ui::GAP).height(Length::Fill).into()
    }
}

/// Espelho de `wsl_ready()` para threads de leitura (abortam se o WSL cair no meio).
pub(crate) static WSL_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A aba Geral (cartão Portas) está à vista: a coleta também lê as portas.
static PORTS_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A aba Processos › Processos está à vista: a coleta também lê os processos (a cada [`PROCS_EVERY`]).
static PROCS_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A aba Processos › Serviços está à vista: a coleta também lê os serviços (a cada [`PROCS_EVERY`]).
static SERVICES_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Esc (mesmo capturado pelo campo de texto) → fim da pesquisa.
fn escape(e: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    use iced::keyboard::{Event as K, Key, key::Named};
    matches!(e, iced::Event::Keyboard(K::KeyPressed { key: Key::Named(Named::Escape), .. })).then_some(Msg::Procs(procs::Msg::SearchEnd))
}
/// Porta vinda do WSL (repasse do `wslrelay`) ou do motor de containers (Docker Desktop, Rancher, Podman): encerrar o
/// repasse derrubaria a rede dele.
pub(crate) fn is_wsl_port(p: &Port) -> bool {
    p.name.eq_ignore_ascii_case("wslrelay.exe") || p.name.eq_ignore_ascii_case("vmmemWSL") || is_engine_relay(&p.name)
}

/// Repasse de portas de um motor de containers do Windows.
fn is_engine_relay(name: &str) -> bool {
    ["com.docker.backend.exe", "host-switch.exe", "gvproxy.exe", "win-sshproxy.exe"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Portas lidas a cada N coletas (5 s).
const PORTS_EVERY: u32 = 5;
/// Processos do sistema que não são "servidor de dev" (fora da lista).
const SYSTEM_PROCS: [&str; 9] = ["System", "svchost.exe", "lsass.exe", "wininit.exe", "services.exe", "spoolsv.exe", "Idle", "smss.exe", "csrss.exe"];

/// Portas em escuta de processos de usuário (sem as do sistema e a faixa dinâmica ≥ 49152), até 16.
fn read_ports() -> Vec<Port> {
    let raw: Vec<(u16, u32)> = frog_devland_win::tools::listening_ports().into_iter().filter(|(p, pid)| *p < 49_152 && *pid > 4).collect();
    let pids: Vec<u32> = raw.iter().map(|(_, pid)| *pid).collect();
    let names = frog_devland_win::sysinfo::process_names(&pids);
    raw.into_iter()
        .filter_map(|(port, pid)| {
            let name = names.iter().find(|(p, _)| *p == pid).map(|(_, n)| n.clone())?;
            (!SYSTEM_PROCS.iter().any(|s| s.eq_ignore_ascii_case(&name))).then_some(Port { port, pid, name })
        })
        .take(16)
        .collect()
}

/// Pausa da coleta (ninguém vê a ilha) e o sinal para a thread acordar.
static PAUSE: (std::sync::Mutex<bool>, std::sync::Condvar) = (std::sync::Mutex::new(false), std::sync::Condvar::new());

/// Pausa/retoma a coleta: pausada, a thread fica parada num `Condvar` (0 CPU) com o `Sampler` (NVML)
/// aberto; retomar não reinicializa nada.
pub fn set_paused(p: bool) {
    let (m, cv) = &PAUSE;
    *m.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = p;
    cv.notify_all();
}

/// Avisa a thread que a subscription caiu (ilha fechada): sai mesmo se estiver pausada.
struct Stop(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        // Sob o lock: o aviso não se perde entre o teste `gone()` e o `wait` da thread.
        let _g = PAUSE.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        PAUSE.1.notify_all();
    }
}

/// Thread de coleta: amostra a cada [`TICK`], parada enquanto pausada; termina quando a subscription cai.
fn samples() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(2, async |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::channel::<Msg>(2);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let _stop = Stop(stop.clone());
        let spawned = std::thread::Builder::new().name("devland-nilo".into()).stack_size(256 * 1024).spawn(move || {
            let mut tx = tx;
            let mut sampler = Sampler::new();
            let mut procs: (Wsl, Apps) = Default::default();
            let mut last_ports: Option<Vec<Port>> = None;
            // Criado ao entrar na sub-aba (sem deltas velhos de CPU); solto ao sair.
            let mut proc_sampler: Option<frog_devland_win::procs::ProcSampler> = None;
            // Leitura pendente (ao entrar na sub-aba, ou a última não coube no canal).
            let (mut procs_due, mut services_due) = (true, true);
            // Mensagem que não coube no canal; última lista de serviços enviada.
            let mut stash: Option<Msg> = None;
            let mut last_services: Option<Vec<frog_devland_win::services::Service>> = None;
            let mut n = 0u32;
            let gone = || stop.load(std::sync::atomic::Ordering::SeqCst);
            loop {
                {
                    // Pausada: dorme no Condvar até retomar ou a ilha fechar (sem timer).
                    let (m, cv) = &PAUSE;
                    let mut p = m.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    while *p && !gone() {
                        p = cv.wait(p).unwrap_or_else(std::sync::PoisonError::into_inner);
                    }
                }
                if gone() {
                    break;
                }
                std::thread::sleep(TICK);
                // Fechou ou pausou durante o sono: não amostra à toa.
                if gone() || tx.is_closed() {
                    break;
                }
                if *PAUSE.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) {
                    continue;
                }
                let s = sampler.sample(n.is_multiple_of(PROCS_EVERY), procs);
                procs = (s.wsl, s.apps);
                n = n.wrapping_add(1);
                // Canal cheio (UI atrasada): descarta esta amostra; fechado: a ilha saiu, encerra.
                if let Err(e) = tx.try_send(Msg::Sample(s))
                    && e.is_disconnected()
                {
                    break;
                }
                // Processos: só com a sub-aba à vista; a 1ª leitura sai logo (memória já certa, CPU na seguinte).
                // Canal cheio (UI atrasada): a mensagem recusada fica guardada e é reenviada no tick
                // seguinte, sem coletar de novo (não aperta a coleta justo com a UI atrasada).
                if let Some(m) = stash.take()
                    && let Err(e) = tx.try_send(m)
                {
                    stash = (!e.is_disconnected()).then(|| e.into_inner());
                }
                if PROCS_WANTED.load(std::sync::atomic::Ordering::Relaxed) {
                    let ps = proc_sampler.get_or_insert_with(frog_devland_win::procs::ProcSampler::new);
                    if stash.is_none() && (procs_due || n.is_multiple_of(PROCS_EVERY)) {
                        procs_due = false;
                        if let Err(e) = tx.try_send(Msg::Procs(procs::Msg::Sample(ps.sample()))) {
                            stash = (!e.is_disconnected()).then(|| e.into_inner());
                        }
                    }
                } else {
                    proc_sampler = None;
                    procs_due = true;
                }
                // Serviços: idem (1ª leitura ao entrar); só avisa a UI quando a lista muda.
                if SERVICES_WANTED.load(std::sync::atomic::Ordering::Relaxed) {
                    if stash.is_none() && (services_due || n.is_multiple_of(PROCS_EVERY)) {
                        services_due = false;
                        let v = frog_devland_win::services::list();
                        if last_services.as_ref() != Some(&v) {
                            last_services = Some(v.clone());
                            if let Err(e) = tx.try_send(Msg::Procs(procs::Msg::Services(v))) {
                                stash = (!e.is_disconnected()).then(|| e.into_inner());
                            }
                        }
                    }
                } else {
                    services_due = true;
                    last_services = None;
                }
                // Portas: só com a aba Geral à vista, a cada `PORTS_EVERY` coletas.
                if PORTS_WANTED.load(std::sync::atomic::Ordering::Relaxed) && n.is_multiple_of(PORTS_EVERY) {
                    // Só avisa a UI quando a lista muda (sem redesenho à toa a cada 5 s).
                    let p = read_ports();
                    if last_ports.as_ref() != Some(&p) {
                        last_ports = Some(p.clone());
                        let _ = tx.try_send(Msg::Ports(p));
                    }
                }
            }
        });
        if spawned.is_err() {
            eprintln!("[frog-devland] nilo: falha ao criar a thread de coleta");
            return;
        }
        while let Some(m) = rx.next().await {
            if out.send(m).await.is_err() {
                break;
            }
        }
    })
}

/// Relógio de animação (`fps` quadros/s) numa thread que só existe enquanto algo anima.
fn clock(fps: &u32) -> impl iced::futures::Stream<Item = Msg> + use<> {
    let period = Duration::from_millis(1000 / u64::from((*fps).max(1)));
    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (mut tx, mut rx) = iced::futures::channel::mpsc::channel::<Instant>(1);
        let spawned = std::thread::Builder::new().name("devland-anim".into()).stack_size(64 * 1024).spawn(move || {
            loop {
                std::thread::sleep(period);
                // Cheio (UI atrasada): pula o quadro; fechado: a animação acabou.
                if let Err(e) = tx.try_send(Instant::now())
                    && e.is_disconnected()
                {
                    break;
                }
            }
        });
        if spawned.is_err() {
            return;
        }
        while let Some(t) = rx.next().await {
            if out.send(Msg::Frame(t)).await.is_err() {
                break;
            }
        }
    })
}

/// Fração `used/total` (0 sem total).
fn frac(used: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { (used as f64 / total as f64) as f32 }
}

/// Percentual inteiro ("23%").
fn pct(x: f32) -> String {
    format!("{}%", (x.clamp(0.0, 1.0) * 100.0).round() as u32)
}

/// GiB com uma casa no separador do idioma ("14,5" em pt-BR, "14.5" em inglês); só o número.
fn gib_n(b: u64) -> String {
    let tenths = (b as f64 / (1u64 << 30) as f64 * 10.0).round() as u64;
    let sep = if frog_devland_i18n::lang() == frog_devland_i18n::Lang::En { '.' } else { ',' };
    format!("{}{sep}{}", tenths / 10, tenths % 10)
}

/// GiB com unidade ("31,7 GB").
fn gib(b: u64) -> String {
    format!("{} GB", gib_n(b))
}

/// Com a Swamp Land no layout, "Limpar com o Claude" vira um pedido ao Wooglet (o texto que ele recebe).
fn wooglet_handoff(wooglet: bool, m: &cleanup::Msg) -> Option<&'static str> {
    (wooglet && matches!(m, cleanup::Msg::Claude)).then_some("/limpeza-pc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_last_n_in_order() {
        let mut r = Ring::default();
        for i in 0..(HISTORY + 5) {
            r.push(i as f32);
        }
        let o = r.ordered();
        assert_eq!(o.len(), HISTORY);
        assert_eq!(o[0], 5.0);
        assert_eq!(*o.last().unwrap(), (HISTORY + 4) as f32);
    }

    #[test]
    fn formats_pt_br() {
        assert_eq!(gib(34_081_026_048), "31,7 GB");
        assert_eq!(gib_n(14_492_631_040), "13,5");
        assert_eq!(gib_n(0), "0,0");
        assert_eq!(pct(0.234), "23%");
        assert_eq!(pct(1.7), "100%");
    }

    fn running() -> Sample {
        Sample { wsl: Wsl { running: true, mem: None }, ..Sample::default() }
    }

    #[test]
    fn limpeza_vai_ao_wooglet_so_com_a_swamp_land() {
        assert_eq!(wooglet_handoff(true, &cleanup::Msg::Claude), Some("/limpeza-pc"));
        assert_eq!(wooglet_handoff(false, &cleanup::Msg::Claude), None, "sem a ilha: o terminal de antes");
        assert_eq!(wooglet_handoff(true, &cleanup::Msg::Refresh), None, "só o botão do Claude");
    }

    #[test]
    fn hold_to_shutdown() {
        let mut n = Nilo::default();
        n.raw.distro = "Ubuntu".into();
        let _ = n.rederive();
        let _ = n.update(Msg::HoldStart(Target::Wsl));
        assert!(n.hold.is_none(), "sem WSL ligado não arma");
        let _ = n.update(Msg::Sample(running()));
        assert!(!n.wsl_ready(), "VM no ar, distro ainda não confirmada");
        assert!(!n.checking, "ambiente não lido: nenhum comando do WSL");
        let _ = n.update(Msg::Distro(true));
        assert!(n.wsl_ready());
        let _ = n.update(Msg::HoldStart(Target::Wsl));
        let since = n.now;
        let _ = n.update(Msg::Frame(since + frog_devland_ui::hold::HOLD / 2));
        assert!(n.hold.as_ref().is_some_and(|h| (h.p - 0.5).abs() < 0.01));
        let _ = n.update(Msg::HoldEnd);
        assert!(n.hold.is_none(), "soltar antes cancela");
        // (não chama o wsl de verdade: pula para "desligando")
        n.wsl_op = WslOp::Stopping(since);
        assert!(!n.wsl_ready(), "desligando: Docker e pastas do WSL param na hora");
        let _ = n.update(Msg::Sample(Sample::default()));
        assert_eq!(n.wsl_op, WslOp::Idle, "WSL parou: fim do desligando");
    }

    #[test]
    fn tabs_animate_and_settle() {
        let mut n = Nilo::default();
        let _ = n.update(Msg::Tab(Tab::Dev));
        assert!(n.animating());
        let t = n.tab_at.unwrap();
        let _ = n.update(Msg::Frame(t + TAB_ANIM / 2));
        let mid = n.tab_pos();
        assert!(mid > 0.0 && mid < 1.0);
        let _ = n.update(Msg::Frame(t + TAB_ANIM));
        assert_eq!(n.tab_pos(), tab_index(Tab::Dev) as f32);
        assert!(n.tab_at.is_none());
    }

    #[test]
    fn wsl_without_an_answer_keeps_the_last_state() {
        let mut n = Nilo { distro_up: true, checking: true, ..Nilo::default() };
        n.eff.wsl = true;
        n.eff.v1 = true;
        let _ = n.update(Msg::DistroUnknown);
        assert!(n.distro_up && n.wsl_ready(), "sem resposta não é \"parou\"");
        assert!(!n.checking, "a próxima consulta pode sair");
    }

    #[test]
    fn debug_steps_cover_every_tab_without_slide() {
        let mut n = Nilo::default();
        assert!(TABS.iter().all(|t| STEPS.iter().any(|s| s.tab() == *t)), "toda aba no roteiro");
        assert_eq!(n.debug_steps(), STEPS.len());
        for (i, s) in STEPS.iter().enumerate() {
            let _ = n.debug_step(i);
            assert_eq!(n.tab, s.tab());
            assert!(n.tab_at.is_none() && n.hold.is_none(), "tela {i}: sem deslize nem segurar");
        }
        let _ = n.debug_step(2);
        assert_eq!(n.dev.sub, dev::Sub::Windows);
        let _ = n.debug_step(99);
        assert_eq!(n.tab, Tab::Options, "além do fim: a última");
    }

    #[test]
    fn stretch_fills_the_island_without_loop() {
        let mut n = Nilo::default();
        let r = rail_total();
        let _ = n.update(Msg::Measured(r - 60.0, 0.0));
        assert_eq!(n.stretch, 60.0, "no mínimo, a base do trilho");
        n.set_size(600.0, r + 200.0);
        assert_eq!(n.stretch, 260.0, "até o fim da ilha");
        // Medida de antes de a ilha crescer, ainda na fila: desconta o esticão daquele quadro.
        let _ = n.update(Msg::Measured(r, 60.0));
        let _ = n.update(Msg::Measured(r + 200.0, 260.0));
        assert_eq!(n.stretch, 260.0, "estável");
        // Duas janelas: nenhuma estica.
        n.set_copies(2);
        assert_eq!(n.stretch, 0.0);
        n.set_copies(1);
        assert_eq!(n.stretch, 260.0);
        // Conteúdo maior que a ilha: sem esticão (rola).
        let _ = n.update(Msg::Measured(r + 900.0, 260.0));
        assert_eq!(n.stretch, 0.0);
    }

    #[test]
    fn group_hold_refuses_critical() {
        use frog_devland_win::procs::Proc;
        let p = |pid, name: &str| Proc { pid, name: name.into(), exe: None, cpu: 0.0, mem: 1 };
        let mut n = Nilo::default();
        let _ = n.update(Msg::Procs(procs::Msg::Sample(vec![p(10, "csrss.exe"), p(11, "notepad.exe"), p(12, "notepad.exe")])));
        assert!(!n.can_hold(&Target::Group("csrss.exe".into())), "crítico não se encerra");
        assert!(n.can_hold(&Target::Group("notepad.exe".into())));
        assert!(!n.can_hold(&Target::Group("sumiu.exe".into())));
        n.procs.drop_group("notepad.exe");
        assert!(!n.can_hold(&Target::Group("notepad.exe".into())), "saiu da lista ao encerrar");
    }

    fn distro(name: &str, version: u8, default: bool) -> frog_devland_win::registry::Distro {
        frog_devland_win::registry::Distro { name: name.into(), base: PathBuf::new(), version, default }
    }

    #[test]
    fn compute_adapts_to_the_machine() {
        use frog_devland_env::{Engine, Env};
        let raw = Cfg { distro: "Ubuntu".into(), projects: r"C:\p".into(), projects_wsl: "/mnt/c/p".into(), ..Cfg::default() };
        // Sem distro escrita, o WSL só entra depois da detecção.
        assert!(!compute(&Cfg { distro: String::new(), ..raw.clone() }, None).1.wsl);
        // Antes da detecção, com distro escrita: como antes da v1.0 (WSL, Docker no WSL, WT).
        let (_, e) = compute(&raw, None);
        assert!(e.wsl && e.docker == Backend::Wsl && matches!(e.terminal, Terminal::Wt(_)));
        // Sem distro: nada do WSL; Docker do Windows direto; sem WT, console e PowerShell.
        let env = Env { containers: Some((Engine::Docker, PathBuf::from(r"C:\D\docker.exe"))), ..Env::default() };
        let (c, e) = compute(&raw, Some(&env));
        assert!(!e.wsl && matches!(e.docker, Backend::Windows(..)) && e.terminal == Terminal::Console);
        assert!(c.projects_wsl.is_empty(), "sem o lado WSL");
        assert!(e.docker_cmd.as_ref().is_some_and(|c| !c.is_wsl()));
        assert!(!e.shortcuts.contains(&dev::Shortcut::Terminal), "sem WT, sem o botão Terminal");
        // A distro configurada não existe: vale a padrão (aqui WSL1).
        let env = Env { distros: vec![distro("Debian", 1, true)], ..Env::default() };
        let (c, e) = compute(&raw, Some(&env));
        assert_eq!(c.distro, "Debian");
        assert!(e.wsl && e.v1 && e.docker == Backend::Wsl);
        // Os dois lados na mesma pasta: uma lista só (fica a do Windows).
        assert!(c.projects_wsl.is_empty() && c.projects == r"C:\p");
        // `wsl = "off"`: some mesmo com distro; `docker = "off"`: sem Docker.
        assert!(!compute(&Cfg { wsl: "off".into(), ..raw.clone() }, Some(&env)).1.wsl);
        assert_eq!(compute(&Cfg { docker: "off".into(), ..raw.clone() }, Some(&env)).1.docker_cmd, None);
        // Git Bash só sem o atalho do MSYS2.
        let sh = |kinds: &[ShellKind]| Env { shells: kinds.iter().map(|k| frog_devland_env::Shell { kind: *k, exe: PathBuf::from(r"C:\x.exe") }).collect(), ..Env::default() };
        let has_git = |e: &Env| compute(&raw, Some(e)).1.shortcuts.contains(&dev::Shortcut::Shell(ShellKind::GitBash));
        assert!(has_git(&sh(&[ShellKind::GitBash])));
        assert!(!has_git(&sh(&[ShellKind::GitBash, ShellKind::Msys2])));
        assert_eq!(compute(&raw, Some(&sh(&[ShellKind::GitBash, ShellKind::Cygwin]))).1.shortcuts, [dev::Shortcut::Shell(ShellKind::GitBash), dev::Shortcut::Shell(ShellKind::Cygwin)], "o Cygwin não tira o Git Bash");
        // Editor: o escolhido se existir; senão, o 1º. O `vscode` da config vale como VS Code.
        let ed = |k| Editor { kind: k, exe: PathBuf::from(r"C:\e.exe") };
        let env = Env { editors: vec![ed(EditorKind::VsCode), ed(EditorKind::JetBrains(0))], ..Env::default() };
        let pick = |raw: &Cfg, env: &Env| compute(raw, Some(env)).1.editor.map(|e| e.kind.key());
        assert_eq!(pick(&Cfg { editor: "idea".into(), ..raw.clone() }, &env), Some("idea"));
        assert_eq!(pick(&Cfg { editor: "rider".into(), ..raw.clone() }, &env), Some("vscode"));
        assert_eq!(pick(&raw, &Env::default()), None);
        assert_eq!(pick(&Cfg { vscode: r"D:\Code.exe".into(), ..raw.clone() }, &Env::default()), Some("vscode"));
        assert!(frog_devland_config::EDITOR_VALUES[1..].iter().all(|k| EditorKind::from_key(k).is_some()) && frog_devland_config::EDITOR_VALUES.len() == 3 + frog_devland_env::JETBRAINS.len());
        let env = Env { distros: vec![distro("Debian", 1, true)], ..Env::default() };
        // `\\wsl.localhost` sem WSL: a pasta não vale (tocá-la ligaria o WSL).
        let unc = Cfg { wsl: "off".into(), projects: r"\\wsl.localhost\Ubuntu\home\eu".into(), ..Cfg::default() };
        assert!(compute(&unc, Some(&env)).0.projects.is_empty());
    }

    #[test]
    fn ports_of_docker_desktop_say_docker() {
        let d = Some("Docker");
        assert_eq!(port_owner("com.docker.backend.exe", d, true), "Docker");
        assert_eq!(port_owner("wslrelay.exe", d, true), "WSL", "com WSL, o repasse é do WSL");
        assert_eq!(port_owner("wslrelay.exe", d, false), "Docker", "sem WSL, só o motor do Docker Desktop");
        assert_eq!(port_owner("com.docker.backend.exe", None, true), "WSL");
    }

    #[test]
    fn without_wsl_nothing_of_it_runs() {
        let mut n = Nilo::default();
        let _ = n.update(Msg::Env(Box::default()));
        let _ = n.update(Msg::Sample(running()));
        let _ = n.update(Msg::Distro(true));
        assert!(!n.wsl_ready() && !n.wsl_running() && !n.checking, "nem consulta a distro");
        let _ = n.update(Msg::StartWsl);
        assert_eq!(n.wsl_op, WslOp::Idle, "sem WSL, nada de ligar");
        let _ = n.update(Msg::HoldStart(Target::Wsl));
        assert!(n.hold.is_none());
    }

    #[test]
    fn wsl1_state_comes_from_the_list() {
        let mut n = Nilo::default();
        let _ = n.update(Msg::Env(Box::new(frog_devland_env::Env { distros: vec![distro("Ubuntu", 1, true)], ..Default::default() })));
        let _ = n.update(Msg::Sample(Sample::default()));
        assert!(n.checking, "WSL1: consulta mesmo sem a VM");
        let _ = n.update(Msg::Distro(true));
        assert!(n.wsl_ready() && n.wsl_state().running, "rodando sem vmmemWSL");
        assert_eq!(n.wsl_state().mem, None);
    }

    #[test]
    fn docker_do_windows_parado_espera() {
        let mut n = Nilo::default();
        let _ = n.update(Msg::Env(Box::new(frog_devland_env::Env { containers: Some((frog_devland_env::Engine::Docker, PathBuf::from(r"C:\D\docker.exe"))), ..Default::default() })));
        let _ = n.update(Msg::Docker(docker::Msg::Listed(Err(docker::Error::Down))));
        assert!(n.docker_parked(), "voltar a ficar visível não relista");
        let _ = n.update(Msg::Tab(Tab::Docker));
        assert!(!n.docker_parked() && n.docker.state == docker::State::Loading, "abrir a aba tenta de novo");
    }

    #[test]
    fn starting_wsl_times_out() {
        let mut n = Nilo::default();
        let t = Instant::now() - START_TIMEOUT - Duration::from_secs(1);
        n.wsl_op = WslOp::Starting(t);
        let _ = n.update(Msg::Sample(Sample::default()));
        assert_eq!(n.wsl_op, WslOp::Idle);
    }
}
