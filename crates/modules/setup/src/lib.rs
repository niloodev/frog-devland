//! Assistente de configuração (janela normal do Windows, não é ilha): na 1ª execução e em "Revisar
//! configuração". Detecta o ambiente antes de perguntar (`frog-devland-env`), mostra o que vai mudar e só
//! grava no "Aplicar": a config num `edit::apply` só (`Change::Setup`) e, nos agentes escolhidos, o MCP e a
//! skill `/tarefas` (crate `agents`). Desenho: `docs/DESIGN.md` › Configuração. Sem `unsafe`.
mod plan;
mod view;

use agents::Kind;
use frog_devland_config::Config;
use frog_devland_env::Env;
use iced::Task;
use std::path::PathBuf;

pub use plan::{Draft, layout};

/// Versão do assistente (vai em `setup`): subir quando um passo novo precisar ser visto por quem já passou.
pub const SETUP_VERSION: u32 = 1;

/// Skill `/tarefas` (Task Land pelo MCP), instalada nos agentes escolhidos.
const TAREFAS: &str = include_str!("../../tasks/assets/tarefas/SKILL.md");

/// Como a janela foi aberta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 1ª execução (sem config): tudo nasce dos padrões e do que foi detectado.
    First,
    /// "Revisar configuração": já preenchido com a config atual, com o passo "Manutenção" no fim.
    Review,
}

/// Passos, na ordem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Welcome,
    Environment,
    Projects,
    Agents,
    Islands,
    Summary,
    Maintenance,
}

impl Step {
    fn all(mode: Mode) -> &'static [Step] {
        match mode {
            Mode::First => &[Step::Welcome, Step::Environment, Step::Projects, Step::Agents, Step::Islands, Step::Summary],
            Mode::Review => &[Step::Welcome, Step::Environment, Step::Projects, Step::Agents, Step::Islands, Step::Summary, Step::Maintenance],
        }
    }
}

/// Lado de uma pasta de projetos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Pasta no Windows.
    Windows,
    /// Pasta dentro da distro do WSL.
    Wsl,
}

/// Ações do passo "Manutenção".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maint {
    /// Registra de novo o MCP e a skill nos agentes encontrados (o exe do app mudou de lugar, porta mudou).
    Repair,
    /// Tira o que o app gravou fora da pasta dele: MCP nos agentes, skills nossas, iniciar com o Windows.
    Remove,
    /// Grava um diagnóstico sem nomes nem caminhos pessoais e mostra no Explorer.
    Diagnostics,
}

/// Uma linha do relatório (`ok` = deu certo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Deu certo.
    pub ok: bool,
    /// O que foi feito (ou o erro).
    pub text: String,
}

/// Mensagens da janela.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Ambiente detectado (fora da UI).
    Detected(Box<Env>),
    /// Próximo passo (ou Aplicar, no Resumo).
    Next,
    /// Passo anterior.
    Back,
    /// Fechar sem gravar (em 1ª execução, grava só `setup` para não voltar a abrir).
    Skip,
    /// Idioma (índice em `plan::LANGS`).
    Lang(usize),
    /// Usar o WSL.
    Wsl(bool),
    /// Distro escolhida.
    Distro(String),
    /// Docker (índice em `plan::DOCKER`).
    Docker(usize),
    /// Terminal (índice em `plan::TERMINAL`).
    Terminal(usize),
    /// Escolher pasta (seletor do Windows, fora da UI).
    Pick(Side),
    /// Pasta escolhida (`None` = cancelou).
    Picked(Side, Option<String>),
    /// Tirar a pasta.
    Clear(Side),
    /// Registrar o MCP no agente.
    Mcp(Kind, bool),
    /// Instalar a skill `/tarefas` no agente.
    Skill(Kind, bool),
    /// Exigir token no MCP.
    Token(bool),
    /// Ilha ligada (índice em `plan::ISLANDS`).
    Island(usize, bool),
    /// Monitor (índice em `plan::MONITORS`).
    Monitor(usize),
    /// Avisar quando sair versão nova.
    Updates(bool),
    /// Status line do Claude Code hoje (lida fora da UI).
    StatusLineRead(Option<claude::StatusLine>),
    /// Ligar a nossa status line (limites na ilha dos agentes).
    StatusLine(bool),
    /// Resultado do "Aplicar".
    Applied(Vec<Line>),
    /// Ação de manutenção.
    Maint(Maint),
    /// Resultado da manutenção.
    MaintDone(Vec<Line>),
}

/// O assistente aberto.
pub struct Setup {
    pub(crate) mode: Mode,
    pub(crate) step: usize,
    pub(crate) env: Option<Env>,
    pub(crate) d: Draft,
    /// Ilhas da config ao abrir (trocar o conjunto refaz o layout).
    pub(crate) orig_islands: [bool; 4],
    pub(crate) dir: PathBuf,
    pub(crate) mcp_port: u16,
    pub(crate) had_token: bool,
    /// Status line do Claude Code hoje (`None` = não deu para ler).
    pub(crate) statusline: Option<claude::StatusLine>,
    pub(crate) busy: bool,
    pub(crate) report: Vec<Line>,
    pub(crate) applied: bool,
    close: bool,
    /// Roteiro de capturas: ambiente fictício.
    debug: bool,
}

/// Roda `f` numa thread curta e devolve o resultado como `Task` (nada bloqueia a UI).
fn bg<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name("devland-io".into()).stack_size(256 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        if ok.is_err() {
            return None;
        }
        rx.await.ok()
    })
    .then(|r| r.map_or_else(Task::none, Task::done))
}

impl Setup {
    /// Abre com a config atual (`dir` = pasta da config). A detecção do ambiente roda já, fora da UI.
    pub fn new(mode: Mode, cfg: &Config, dir: PathBuf) -> (Self, Task<Msg>) {
        let d = Draft::from_config(cfg, mode);
        let s = Self {
            mode,
            step: 0,
            env: None,
            orig_islands: d.islands,
            d,
            dir,
            mcp_port: cfg.mcp.port,
            had_token: !cfg.mcp.token.is_empty(),
            statusline: None,
            busy: false,
            report: Vec::new(),
            applied: false,
            close: false,
            debug: false,
        };
        let line = bg(|| Msg::StatusLineRead(claude::statusline_state().ok()));
        (s, Task::batch([bg(|| Msg::Detected(Box::new(frog_devland_env::detect()))), line]))
    }

    /// Telas do roteiro de capturas (`debug-shot`): um passo por tela.
    pub fn debug_steps(&self) -> usize {
        self.steps().len()
    }

    /// Captura (`debug-shot`): vai ao passo `i` com um ambiente fictício fixo (nada da máquina na imagem).
    pub fn debug_step(&mut self, i: usize) {
        let d = |n: &str, def: bool| frog_devland_env::Distro { name: n.into(), base: PathBuf::new(), version: 2, default: def };
        let env = Env {
            distros: vec![d("Ubuntu", true), d("Debian", false)],
            wt: Some(PathBuf::from(r"C:\Users\dev\AppData\Local\Microsoft\WindowsApps\wt.exe")),
            claude: Some(PathBuf::from(r"C:\Users\dev\.local\bin\claude.exe")),
            ..Env::default()
        };
        if self.env.is_none() {
            self.d.fill_from_env(&env, self.mode);
            self.d.projects = r"C:\Users\dev\projects".into();
        }
        self.statusline = Some(claude::StatusLine::None);
        self.env = Some(env);
        self.debug = true;
        self.step = i.min(self.steps().len() - 1);
        self.busy = false;
    }

    /// O app deve fechar a janela (concluído ou pulado).
    pub fn wants_close(&self) -> bool {
        self.close
    }

    pub(crate) fn steps(&self) -> &'static [Step] {
        Step::all(self.mode)
    }

    pub(crate) fn current(&self) -> Step {
        self.steps()[self.step.min(self.steps().len() - 1)]
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        match m {
            // Capturas: o ambiente fictício fica (a detecção real que chegar depois não entra).
            Msg::Detected(_) if self.debug => Task::none(),
            Msg::Detected(e) => {
                self.d.fill_from_env(&e, self.mode);
                self.env = Some(*e);
                Task::none()
            }
            Msg::Next if self.current() == Step::Summary && !self.applied => self.apply(),
            Msg::Next if self.step + 1 < self.steps().len() => {
                self.step += 1;
                Task::none()
            }
            Msg::Next => {
                self.close = true;
                Task::none()
            }
            Msg::Back => {
                self.step = self.step.saturating_sub(1);
                Task::none()
            }
            Msg::Skip => {
                self.close = true;
                if self.mode == Mode::First && !self.applied {
                    // Pular também conta como visto: a janela não volta a cada partida.
                    let dir = self.dir.clone();
                    let plan = frog_devland_config::edit::SetupPlan { setup: Some(SETUP_VERSION), ..Default::default() };
                    return bg(move || {
                        let _ = frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::Setup(Box::new(plan)));
                    })
                    .discard();
                }
                Task::none()
            }
            Msg::Lang(i) => {
                self.d.language = plan::LANGS.get(i).map_or("auto", |l| l.0);
                // A própria janela já mostra o idioma escolhido.
                frog_devland_i18n::set(frog_devland_i18n::resolve(self.d.language, frog_devland_win::system::locale_name()));
                Task::none()
            }
            Msg::Wsl(on) => {
                self.d.wsl = on;
                Task::none()
            }
            Msg::Distro(n) => {
                self.d.distro = n;
                Task::none()
            }
            Msg::Docker(i) => {
                self.d.docker = plan::DOCKER.get(i).map_or("auto", |d| d.0);
                Task::none()
            }
            Msg::Terminal(i) => {
                self.d.terminal = plan::TERMINAL.get(i).map_or("auto", |d| d.0);
                Task::none()
            }
            Msg::Pick(side) => {
                let distro = self.d.distro.clone();
                bg(move || {
                    let _com = frog_devland_win::launch::com_sta();
                    let start = match side {
                        Side::Windows => frog_devland_win::system::user_profile().map(std::path::Path::to_path_buf),
                        Side::Wsl => Some(PathBuf::from(format!(r"\\wsl.localhost\{distro}"))),
                    };
                    let title = match side {
                        Side::Windows => frog_devland_i18n::t!("Pasta de projetos no Windows", "Projects folder on Windows"),
                        Side::Wsl => frog_devland_i18n::t!("Pasta de projetos no WSL", "Projects folder in WSL"),
                    };
                    let picked = frog_devland_win::tools::pick_folder(title, start.as_deref());
                    Msg::Picked(side, picked.and_then(|p| plan::folder_value(side, &p, &distro)))
                })
            }
            Msg::Picked(side, Some(v)) => {
                match side {
                    Side::Windows => self.d.projects = v,
                    Side::Wsl => self.d.projects_wsl = v,
                }
                Task::none()
            }
            Msg::Picked(_, None) => Task::none(),
            Msg::Clear(side) => {
                match side {
                    Side::Windows => self.d.projects.clear(),
                    Side::Wsl => self.d.projects_wsl.clear(),
                }
                Task::none()
            }
            Msg::Mcp(k, on) => {
                self.d.mcp[k as usize] = on;
                Task::none()
            }
            Msg::Skill(k, on) => {
                self.d.skill[k as usize] = on;
                Task::none()
            }
            Msg::Token(on) => {
                self.d.token = on;
                Task::none()
            }
            Msg::Island(i, on) => {
                if let Some(x) = self.d.islands.get_mut(i) {
                    *x = on;
                }
                Task::none()
            }
            Msg::StatusLineRead(_) if self.debug => Task::none(),
            Msg::StatusLineRead(l) => {
                // Sem status line (ou já a nossa): ligada por padrão. A de outro programa só se a pessoa pedir.
                self.d.statusline = matches!(l, Some(claude::StatusLine::None | claude::StatusLine::Ours));
                self.statusline = l;
                Task::none()
            }
            Msg::StatusLine(on) => {
                self.d.statusline = on;
                Task::none()
            }
            Msg::Updates(on) => {
                self.d.updates = on;
                Task::none()
            }
            Msg::Monitor(i) => {
                self.d.monitor = plan::MONITORS.get(i).map_or("primary", |m| m.0);
                Task::none()
            }
            Msg::Applied(lines) | Msg::MaintDone(lines) => {
                self.busy = false;
                self.applied = self.applied || self.current() == Step::Summary;
                self.report = lines;
                Task::none()
            }
            Msg::Maint(a) if !self.busy => {
                self.busy = true;
                self.report.clear();
                let (port, token_on) = (self.mcp_port, self.had_token);
                let dir = self.dir.clone();
                let env = self.env.clone().unwrap_or_default();
                bg(move || Msg::MaintDone(plan::maintain(a, &env, &dir, port, token_on)))
            }
            Msg::Maint(_) => Task::none(),
        }
    }

    /// "Aplicar": config de uma vez + agentes; o relatório diz o que foi feito.
    fn apply(&mut self) -> Task<Msg> {
        if self.busy {
            return Task::none();
        }
        self.busy = true;
        self.report.clear();
        let (d, dir, env, port) = (self.d.clone(), self.dir.clone(), self.env.clone().unwrap_or_default(), self.mcp_port);
        let (mode, orig, had_token) = (self.mode, self.orig_islands, self.had_token);
        bg(move || Msg::Applied(plan::apply(&d, mode, orig, had_token, &env, &dir, port)))
    }

    /// A janela.
    pub fn view(&self, l: &frog_devland_ui::Look) -> iced::Element<'_, Msg> {
        view::view(self, l)
    }
}
