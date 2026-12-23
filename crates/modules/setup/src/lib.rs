//! Assistente de configuração (janela normal do Windows, não é ilha): na 1ª execução e em "Revisar
//! configuração". Detecta o ambiente antes de perguntar (`frog-devland-env`), mostra o que vai mudar e só
//! grava no "Aplicar": a config num `edit::apply` só (`Change::Setup`) e, nos agentes escolhidos, o MCP e a
//! skill `/tarefas` (crate `agents`). Desenho: `docs/DESIGN.md` › Configuração. Sem `unsafe`.
mod plan;
mod view;

use agents::Kind;
use frog_devland_config::Config;
use frog_devland_env::Env;
use iced::{Subscription, Task};
use std::path::PathBuf;

pub use plan::{Draft, layout};

/// Versão do assistente (vai em `setup`): subir quando um passo novo precisar ser visto por quem já passou.
pub const SETUP_VERSION: u32 = 1;

const TAREFAS_PT: &str = include_str!("../../tasks/assets/tarefas/SKILL.md");
const TAREFAS_EN: &str = include_str!("../../tasks/assets/tarefas/SKILL.en.md");

/// Skill `/tarefas` (Task Land pelo MCP), instalada nos agentes escolhidos, no idioma da interface.
fn tarefas() -> &'static str {
    frog_devland_i18n::m!(TAREFAS_PT, TAREFAS_EN)
}

/// Hashes de todo texto nosso da `/tarefas`: as versões publicadas e os dois idiomas de agora.
fn tarefas_known() -> Vec<u64> {
    TAREFAS_KNOWN.into_iter().chain([TAREFAS_PT, TAREFAS_EN].map(agents::text_hash)).collect()
}

/// Idioma do último [`refresh_skills`] (`true` = inglês; `None` = ainda não rodou). A prévia do assistente troca o
/// idioma global antes de gravar: comparar com ele perderia a troca.
static SKILLS_LANG: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

fn english() -> bool {
    std::ptr::eq(tarefas(), TAREFAS_EN)
}

/// O idioma mudou desde o último [`refresh_skills`].
pub fn skills_stale() -> bool {
    *SKILLS_LANG.lock().unwrap_or_else(std::sync::PoisonError::into_inner) != Some(english())
}
/// `text_hash` das versões publicadas até a v1.2 (antes do `skills.json`).
const TAREFAS_KNOWN: [u64; 4] = [0xa555_09d4_ae4e_6668, 0x1ab0_9847_d81c_a56c, 0x4979_2de9_b4ea_96e3, 0xce59_bfa5_c239_8ece];

/// App noutra versão ou noutro idioma: a `/tarefas` já instalada e que ninguém editou acompanha. Bloqueia.
pub fn refresh_skills() -> Result<bool, String> {
    let Some(home) = frog_devland_win::system::user_profile().filter(|_| frog_devland_win::app::is_default()) else { return Ok(false) };
    *SKILLS_LANG.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(english());
    let (mut any, mut errs) = (false, Vec::new());
    // Um agente com problema não segura os outros.
    for k in agents::Kind::SKILL_DIRS {
        match agents::refresh_skill(k, home, "tarefas", tarefas(), &tarefas_known()) {
            Ok(r) => any |= r,
            Err(e) => errs.push(e),
        }
    }
    if errs.is_empty() { Ok(any) } else { Err(errs.join("; ")) }
}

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
    /// Registrar a ponte do MCP no agente de dentro da distro.
    McpWsl(Kind, bool),
    /// Os agentes da distro, lidos ao entrar no passo Agentes.
    WslAgents(plan::WslAgents),
    /// "Tentar de novo" no cartão da distro.
    WslRetry,
    /// Instalar a skill `/tarefas` no agente.
    Skill(Kind, bool),
    /// Exigir token no MCP.
    Token(bool),
    /// Ilha ligada (índice em `plan::ISLANDS`).
    Island(usize, bool),
    /// Monitor (índice em `plan::MONITORS`).
    Monitor(usize),
    /// Versão nova: posição em `UpdateMode::ALL`.
    Updates(usize),
    /// Status line do Claude Code hoje (lida fora da UI).
    StatusLineRead(Option<claude::StatusLine>),
    /// "Revisar": o que já está nos agentes (MCP registrado, skill nossa; por `Kind as usize`), lido fora da UI.
    Integrations(plan::PerAgent, plan::PerAgent),
    /// Ligar a nossa status line (limites na ilha dos agentes).
    StatusLine(bool),
    /// Resultado do "Aplicar".
    Applied(Vec<Line>),
    /// Ação de manutenção.
    Maint(Maint),
    /// Resultado da manutenção.
    MaintDone(Vec<Line>),
    /// "Pular" gravou só `setup` (ou não conseguiu).
    Skipped(Result<(), String>),
    /// A distro está desligada: a pasta do WSL não é escolhida (abrir ligaria o WSL).
    DistroOff,
    /// Começou a segurar "Remover integrações".
    HoldStart,
    /// Soltou (ou saiu) antes do fim.
    HoldEnd,
    /// Quadro de animação enquanto segura.
    Frame(std::time::Instant),
}

/// O assistente aberto.
pub struct Setup {
    pub(crate) mode: Mode,
    pub(crate) step: usize,
    pub(crate) env: Option<Env>,
    pub(crate) d: Draft,
    /// O rascunho como chegou (config + detecção + status line + o que está nos agentes): em "Revisar", sem
    /// mudanças não há o que aplicar. Tirado só quando todas as leituras chegaram ([`Setup::snapshot`]).
    orig_d: Option<Draft>,
    /// A status line já foi lida (mesmo que sem sucesso).
    got_statusline: bool,
    /// O estado dos agentes já foi lido (só "Revisar"; na 1ª execução nasce `true`).
    got_integrations: bool,
    /// Ilhas da config ao abrir (trocar o conjunto refaz o layout).
    pub(crate) orig_islands: [bool; 4],
    pub(crate) dir: PathBuf,
    pub(crate) mcp_port: u16,
    pub(crate) had_token: bool,
    /// Status line do Claude Code hoje (`None` = não deu para ler).
    pub(crate) statusline: Option<claude::StatusLine>,
    /// Segurando "Remover integrações" (destrutivo: 0,9 s).
    pub(crate) hold: Option<frog_devland_ui::hold::Hold<()>>,
    /// Tentou escolher a pasta do WSL com a distro desligada.
    pub(crate) distro_off: bool,
    /// Agentes da distro escolhida (`None` = ainda lendo, ou sem WSL).
    pub(crate) wsl_agents: Option<plan::WslAgents>,
    /// Distro sendo lida agora (uma leitura por vez).
    wsl_reading: Option<String>,
    pub(crate) busy: bool,
    pub(crate) report: Vec<Line>,
    pub(crate) applied: bool,
    /// O relatório é da manutenção (não do "Aplicar").
    pub(crate) maint_report: bool,
    /// Idioma da UI ao abrir: "Fechar sem gravar" volta a ele.
    orig_lang: frog_devland_i18n::Lang,
    close: bool,
    /// Roteiro de capturas: ambiente fictício.
    debug: bool,
}

// Leituras e gravações numa thread curta, como `Task` (nada bloqueia a UI): o mesmo `bg` da Dev.
use nilo::bg;

/// O que o "Pular" da 1ª execução grava: só `setup` (a janela não volta a cada partida). Bloqueia.
fn write_skip(dir: &std::path::Path) -> Result<(), String> {
    let plan = frog_devland_config::edit::SetupPlan { setup: Some(SETUP_VERSION), ..Default::default() };
    frog_devland_config::edit::apply(dir, &frog_devland_config::edit::Change::Setup(Box::new(plan)))
}

impl Setup {
    /// Abre com a config atual (`dir` = pasta da config). A detecção do ambiente (e, em "Revisar", o que já
    /// está nos agentes) roda já, fora da UI.
    pub fn new(mode: Mode, cfg: &Config, dir: PathBuf) -> (Self, Task<Msg>) {
        let d = Draft::from_config(cfg, mode);
        let s = Self {
            mode,
            step: 0,
            env: None,
            orig_islands: d.islands,
            orig_d: None,
            got_statusline: false,
            got_integrations: mode == Mode::First,
            d,
            dir,
            mcp_port: cfg.mcp.port,
            had_token: !cfg.mcp.token.is_empty(),
            statusline: None,
            hold: None,
            distro_off: false,
            wsl_agents: None,
            wsl_reading: None,
            busy: false,
            report: Vec::new(),
            applied: false,
            maint_report: false,
            orig_lang: frog_devland_i18n::lang(),
            close: false,
            debug: false,
        };
        let line = bg(|| Msg::StatusLineRead(claude::statusline_state().ok()));
        let mut tasks = vec![bg(|| Msg::Detected(Box::new(frog_devland_env::detect()))), line];
        if mode == Mode::Review {
            tasks.push(bg(|| {
                let (mcp, skill) = plan::integrations();
                Msg::Integrations(mcp, skill)
            }));
        }
        (s, Task::batch(tasks))
    }

    /// O rascunho "como chegou" ([`Setup::needs_apply`]), uma vez, quando a detecção, a status line e (em
    /// "Revisar") o estado dos agentes já chegaram, em qualquer ordem.
    fn snapshot(&mut self) {
        if self.orig_d.is_none() && self.env.is_some() && self.got_statusline && self.got_integrations {
            self.orig_d = Some(self.d.clone());
        }
    }

    /// Telas do roteiro de capturas (`debug-shot`): um passo por tela.
    pub fn debug_steps(&self) -> usize {
        self.steps().len() + 4
    }

    /// Passos extras do roteiro: janela alta, para caber o cartão da distro e o que vem depois dele.
    pub fn debug_height(&self, i: usize) -> f32 {
        if i < self.steps().len() { 640.0 } else { 1240.0 }
    }

    /// Captura (`debug-shot`): vai ao passo `i` com um ambiente fictício fixo (nada da máquina na imagem).
    pub fn debug_step(&mut self, i: usize) {
        let d = |n: &str, def: bool| frog_devland_env::Distro { name: n.into(), base: PathBuf::new(), version: 2, default: def };
        let env = Env {
            distros: vec![d("Ubuntu", true), d("Debian", false)],
            wt: Some(PathBuf::from(r"C:\Users\dev\AppData\Local\Microsoft\WindowsApps\wt.exe")),
            claude: Some(PathBuf::from(r"C:\Users\dev\.local\bin\claude.exe")),
            copilot: Some(PathBuf::from(r"C:\Users\dev\AppData\Local\Microsoft\WinGet\Links\copilot.exe")),
            opencode: Some(PathBuf::from(r"C:\Users\dev\AppData\Local\Microsoft\WinGet\Links\opencode.exe")),
            ..Env::default()
        };
        // 1º passo da captura: o rascunho vira o fixo (mesmo que a detecção real já tenha chegado).
        if !self.debug {
            self.d.fill_from_env(&env, self.mode);
            self.d.projects = r"C:\Users\dev\projects".into();
            // O estado real dos agentes pode ter chegado antes do 1º passo: a captura usa o fixo (Claude
            // Code, Copilot e opencode encontrados; Codex e Antigravity não), nunca o desta máquina.
            self.d.mcp = [true, false, true, false, true];
            self.d.skill = self.d.mcp;
            self.d.statusline = false;
            // Um agente já com a ponte, o outro marcado agora: as duas linhas do cartão e a do Resumo.
            self.d.mcp_wsl = [false, true];
        }
        // Depois dos passos, os outros estados do cartão da distro e um "Aplicar" com falha.
        let (steps, both) = (self.steps(), [true, true]);
        let at = |s: Step| steps.iter().position(|x| *x == s).unwrap_or(0);
        let ready = plan::WslState::Ready { found: both, registered: [true, false], taken: [false, false] };
        let (step, state) = match i.checked_sub(steps.len()) {
            None => (i, Some(ready)),
            Some(0) => (at(Step::Agents), None),
            Some(1) => (at(Step::Agents), Some(plan::WslState::Off)),
            Some(2) => (at(Step::Agents), Some(plan::WslState::Ready { found: [false; 2], registered: [false; 2], taken: [false; 2] })),
            Some(_) => (at(Step::Summary), Some(ready)),
        };
        self.wsl_agents = state.map(|state| plan::WslAgents { distro: "Ubuntu".into(), state });
        self.report = if i > steps.len() + 2 {
            let l = |ok, t: &str| Line { ok, text: t.into() };
            vec![l(true, "Configuração gravada"), l(false, "Codex · Ubuntu: MCP não registrado (a distro está desligada)")]
        } else {
            Vec::new()
        };
        self.statusline = Some(claude::StatusLine::None);
        self.env = Some(env);
        self.debug = true;
        self.step = step;
        self.busy = false;
    }

    /// O Resumo pede "Aplicar": sempre na 1ª execução; em "Revisar", só se algo mudou.
    pub(crate) fn needs_apply(&self) -> bool {
        self.mode == Mode::First || self.orig_d.as_ref() != Some(&self.d)
    }

    /// Os agentes da distro escolhida ainda estão sendo lidos.
    pub(crate) fn reading_wsl(&self) -> bool {
        self.d.wsl && self.wsl_reading.as_ref() == Some(&self.d.distro)
    }

    /// No passo Agentes, lê os de dentro da distro: na 1ª vez, com outra distro ou se ela estava desligada
    /// (voltar ao passo tenta de novo; nada liga o WSL). Também se não achou nenhum: a pessoa pode ter instalado.
    fn read_wsl_agents(&mut self) -> Task<Msg> {
        let read = self.wsl_agents.as_ref().is_some_and(|w| w.distro == self.d.distro && matches!(w.state, plan::WslState::Ready { found, .. } if found != [false; 2]));
        let reading = self.wsl_reading.as_ref() == Some(&self.d.distro);
        if self.debug || read || reading || self.current() != Step::Agents || !self.d.wsl || self.d.distro.is_empty() {
            return Task::none();
        }
        self.wsl_reading = Some(self.d.distro.clone());
        self.wsl_agents = None;
        self.d.mcp_wsl = [false; 2];
        let distro = self.d.distro.clone();
        bg(move || Msg::WslAgents(plan::wsl_agents(distro)))
    }

    /// Relatório da manutenção não segue para outro passo.
    fn clear_maint_report(&mut self) {
        if self.maint_report {
            self.report.clear();
            self.maint_report = false;
        }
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

    /// Quadros só enquanto segura "Remover integrações".
    pub fn subscription(&self) -> Subscription<Msg> {
        if self.hold.is_some() { iced::window::frames().map(Msg::Frame) } else { Subscription::none() }
    }

    /// Tecla na janela: Enter = o primário (se dá), Esc = pular / fechar sem gravar.
    pub fn key(&mut self, enter: bool) -> Task<Msg> {
        if self.busy {
            return Task::none();
        }
        if !enter {
            return self.update(Msg::Skip);
        }
        if self.env.is_some() { self.update(Msg::Next) } else { Task::none() }
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        // Mudou o rascunho depois de aplicar: o primário volta a ser "Aplicar" (nada se perde calado).
        let edits = matches!(
            m,
            Msg::Lang(_) | Msg::Wsl(_) | Msg::Distro(_) | Msg::Docker(_) | Msg::Terminal(_) | Msg::Picked(_, Some(_)) | Msg::Clear(_) | Msg::Mcp(..) | Msg::McpWsl(..) | Msg::Skill(..) | Msg::Token(_) | Msg::Island(..) | Msg::Monitor(_) | Msg::Updates(_) | Msg::StatusLine(_)
        );
        if edits && self.applied {
            self.applied = false;
            self.report.clear();
        }
        match m {
            // Capturas: o ambiente fictício fica (a detecção real que chegar depois não entra).
            Msg::Detected(_) if self.debug => Task::none(),
            Msg::Detected(e) => {
                self.d.fill_from_env(&e, self.mode);
                self.env = Some(*e);
                self.snapshot();
                Task::none()
            }
            // O Resumo ainda não sabe o que há na distro: "Aplicar" espera a resposta.
            Msg::Next if self.current() == Step::Summary && self.reading_wsl() => Task::none(),
            Msg::Next if self.current() == Step::Summary && !self.applied && self.needs_apply() => self.apply(),
            Msg::Next if self.step + 1 < self.steps().len() => {
                self.step += 1;
                self.clear_maint_report();
                self.read_wsl_agents()
            }
            Msg::Next => {
                self.close = true;
                Task::none()
            }
            Msg::Back => {
                self.step = self.step.saturating_sub(1);
                self.clear_maint_report();
                self.read_wsl_agents()
            }
            Msg::Skip => {
                if !self.applied {
                    // O idioma trocado só para ver a janela não fica no app.
                    frog_devland_i18n::set(self.orig_lang);
                }
                if self.mode == Mode::First && !self.applied {
                    // Pular também conta como visto: a janela não volta a cada partida. Fecha depois de gravar
                    // (com erro, fica aberta e mostra o motivo).
                    self.busy = true;
                    let dir = self.dir.clone();
                    return bg(move || Msg::Skipped(write_skip(&dir)));
                }
                self.close = true;
                Task::none()
            }
            Msg::Skipped(Ok(())) => {
                self.busy = false;
                self.close = true;
                Task::none()
            }
            Msg::Skipped(Err(e)) => {
                self.busy = false;
                self.maint_report = true;
                self.report = vec![Line { ok: false, text: frog_devland_i18n::fmt(frog_devland_i18n::t!("Configuração não gravada: {}", "Settings not saved: {}"), &[&e]) }];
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
                self.d.distro_set = true;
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
                self.distro_off = false;
                let distro = self.d.distro.clone();
                bg(move || {
                    // Abrir `\\wsl.localhost` liga a distro: só com ela já rodando (o app nunca liga o WSL).
                    if side == Side::Wsl && nilo::distro_running_checked(&distro) != Some(true) {
                        return Msg::DistroOff;
                    }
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
            Msg::DistroOff => {
                self.distro_off = true;
                Task::none()
            }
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
            Msg::McpWsl(k, on) => {
                self.d.mcp_wsl[k as usize] = on;
                Task::none()
            }
            Msg::WslRetry => self.read_wsl_agents(),
            // Resposta de outra distro (trocada enquanto lia): não vale.
            Msg::WslAgents(w) if self.debug || w.distro != self.d.distro => Task::none(),
            Msg::WslAgents(w) => {
                self.wsl_reading = None;
                self.d.fill_from_wsl(&w, self.mode);
                // Leitura, não escolha: "nada mudou" continua valendo.
                if let Some(o) = self.orig_d.as_mut() {
                    o.mcp_wsl = self.d.mcp_wsl;
                }
                self.wsl_agents = Some(w);
                Task::none()
            }
            Msg::Skill(k, on) => {
                // A pasta é a mesma para vários agentes: ligar ou desligar vale para todos os encontrados que a usam.
                let dir = |k: Kind| k.skills_dir(std::path::Path::new("~"));
                for x in Kind::ALL.into_iter().filter(|x| dir(*x) == dir(k)) {
                    self.d.skill[x as usize] = on && self.env.as_ref().is_some_and(|e| x.exe(e).is_some());
                }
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
            Msg::StatusLineRead(_) | Msg::Integrations(..) if self.debug => Task::none(),
            Msg::StatusLineRead(l) => {
                // Sem o Claude Code detectado, desligada (se a detecção chegar depois, ela desliga).
                let found = self.env.as_ref().is_none_or(|e| e.claude.is_some());
                self.d.statusline = found && plan::statusline_default(l.as_ref(), self.mode);
                self.statusline = l;
                self.got_statusline = true;
                self.snapshot();
                Task::none()
            }
            Msg::Integrations(mcp, skill) => {
                self.d.fill_from_agents(mcp, skill);
                self.got_integrations = true;
                self.snapshot();
                Task::none()
            }
            Msg::StatusLine(on) => {
                self.d.statusline = on;
                Task::none()
            }
            Msg::Updates(i) => {
                self.d.updates = frog_devland_config::UpdateMode::ALL.get(i).copied().unwrap_or_default();
                Task::none()
            }
            Msg::Monitor(i) => {
                self.d.monitor = plan::MONITORS.get(i).map_or("primary", |m| m.0);
                Task::none()
            }
            Msg::Applied(lines) => {
                self.busy = false;
                // Com alguma falha, o primário continua "Aplicar" (tentar de novo).
                self.applied = lines.iter().all(|l| l.ok);
                self.maint_report = false;
                self.report = lines;
                Task::none()
            }
            Msg::MaintDone(lines) => {
                self.busy = false;
                self.maint_report = true;
                self.report = lines;
                Task::none()
            }
            Msg::Maint(a) if !self.busy => {
                self.busy = true;
                self.report.clear();
                let port = self.mcp_port;
                let dir = self.dir.clone();
                let env = self.env.clone().unwrap_or_default();
                // A distro da config gravada (a do rascunho pode não ter sido aplicada); sem nome, a padrão.
                let distro = frog_devland_config::load(&dir).ok().filter(|l| l.config.nilo.wsl != "off").and_then(|l| Some(l.config.nilo.distro).filter(|d| !d.is_empty()).or_else(|| env.default_distro().map(str::to_owned)));
                bg(move || Msg::MaintDone(plan::maintain(a, &env, &dir, port, distro.as_deref())))
            }
            Msg::Maint(_) => Task::none(),
            Msg::HoldStart if !self.busy => {
                self.hold = Some(frog_devland_ui::hold::Hold::new((), std::time::Instant::now()));
                Task::none()
            }
            Msg::HoldStart => Task::none(),
            Msg::HoldEnd => {
                self.hold = None;
                Task::none()
            }
            Msg::Frame(at) => match self.hold.as_mut().map(|h| h.advance(at)) {
                Some(true) => {
                    self.hold = None;
                    self.update(Msg::Maint(Maint::Remove))
                }
                _ => Task::none(),
            },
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

#[cfg(test)]
mod tests {
    //! Máquina de estados sem I/O: as `Task` de `bg` não rodam (ninguém as executa); as leituras chegam
    //! como mensagens fictícias.
    use super::*;
    use claude::StatusLine;
    use frog_devland_i18n::Lang;

    /// O idioma é global: os testes que podem mudá-lo (Lang, Skip) não rodam juntos.
    fn lock() -> std::sync::MutexGuard<'static, ()> {
        static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
        L.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn cfg() -> Config {
        frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).unwrap().config
    }

    fn env() -> Box<Env> {
        Box::new(Env { claude: Some(PathBuf::from(r"C:\c.exe")), ..Env::default() })
    }

    fn open(mode: Mode) -> Setup {
        Setup::new(mode, &cfg(), PathBuf::new()).0
    }

    /// Só o Claude Code.
    const CLAUDE: plan::PerAgent = [true, false, false, false, false];

    /// "Revisar" com todas as leituras: Claude Code com a nossa status line, MCP e skill já nossos.
    fn review_ready() -> Setup {
        let mut s = open(Mode::Review);
        let _ = s.update(Msg::Detected(env()));
        let _ = s.update(Msg::StatusLineRead(Some(StatusLine::Ours)));
        let _ = s.update(Msg::Integrations(CLAUDE, CLAUDE));
        s
    }

    #[test]
    fn apply_waits_for_the_agents_of_the_chosen_distro() {
        let _g = lock();
        let mut s = open(Mode::First);
        let _ = s.update(Msg::Detected(env()));
        (s.d.wsl, s.d.distro) = (true, "Ubuntu".into());
        let at = |s: &Setup, x: Step| s.steps().iter().position(|y| *y == x).unwrap();
        s.step = at(&s, Step::Agents);
        let _ = s.update(Msg::WslRetry);
        s.step = at(&s, Step::Summary);
        let _ = s.update(Msg::Next);
        assert!(s.reading_wsl() && !s.busy, "ainda lendo: não aplica");
        let ready = |distro: &str| Msg::WslAgents(plan::WslAgents { distro: distro.into(), state: plan::WslState::Ready { found: [true, false], registered: [false; 2], taken: [false; 2] } });
        let _ = s.update(ready("Debian"));
        assert!(s.reading_wsl() && s.d.mcp_wsl == [false; 2], "resposta de outra distro não vale");
        let _ = s.update(ready("Ubuntu"));
        assert!(!s.reading_wsl() && s.d.mcp_wsl == [true, false]);
        let _ = s.update(Msg::Next);
        assert!(s.busy, "agora aplica");
    }

    #[test]
    fn snapshot_waits_for_every_read_in_any_order() {
        let _g = lock();
        let mut a = open(Mode::Review);
        let _ = a.update(Msg::Detected(env()));
        let _ = a.update(Msg::StatusLineRead(Some(StatusLine::Ours)));
        assert!(a.orig_d.is_none(), "falta o estado dos agentes");
        let _ = a.update(Msg::Integrations(CLAUDE, [false; agents::COUNT]));
        assert_eq!(a.orig_d.as_ref(), Some(&a.d));
        // Ordem inversa: a status line antes da detecção.
        let mut b = open(Mode::Review);
        let _ = b.update(Msg::Integrations(CLAUDE, [false; agents::COUNT]));
        let _ = b.update(Msg::StatusLineRead(Some(StatusLine::Ours)));
        assert!(b.orig_d.is_none(), "falta a detecção");
        let _ = b.update(Msg::Detected(env()));
        assert_eq!(b.orig_d.as_ref(), Some(&b.d));
        assert_eq!(a.d, b.d);
        assert!(!a.needs_apply() && !b.needs_apply(), "nada mudou");
        assert!(a.d.statusline && a.d.mcp == CLAUDE && a.d.skill == [false; agents::COUNT], "parte do estado real");
        // 1ª execução: sem o estado dos agentes; status line de outro programa não liga sozinha.
        let mut f = open(Mode::First);
        let _ = f.update(Msg::StatusLineRead(Some(StatusLine::Other("x".into()))));
        assert!(f.orig_d.is_none());
        let _ = f.update(Msg::Detected(env()));
        assert!(f.orig_d.is_some() && !f.d.statusline && f.d.mcp == CLAUDE && f.d.skill == CLAUDE);
        // Sem o Claude Code, a status line fica desligada em qualquer ordem.
        let mut g = open(Mode::First);
        let _ = g.update(Msg::Detected(Box::default()));
        let _ = g.update(Msg::StatusLineRead(Some(StatusLine::None)));
        assert!(!g.d.statusline);
    }

    #[test]
    fn review_without_changes_goes_to_maintenance() {
        let _g = lock();
        let mut s = review_ready();
        s.step = s.steps().iter().position(|x| *x == Step::Summary).unwrap();
        let _ = s.update(Msg::Next);
        assert_eq!(s.current(), Step::Maintenance);
        assert!(!s.busy && !s.applied, "nada aplicado");
    }

    #[test]
    fn editing_after_apply_asks_to_apply_again() {
        let _g = lock();
        let mut s = review_ready();
        let _ = s.update(Msg::Applied(vec![Line { ok: true, text: "ok".into() }]));
        assert!(s.applied && !s.busy);
        let _ = s.update(Msg::Token(false));
        assert!(!s.applied && s.report.is_empty());
    }

    #[test]
    fn skip_on_first_run_closes_only_after_saving() {
        let _g = lock();
        let mut s = open(Mode::First);
        let _ = s.update(Msg::Detected(env()));
        // Esc = Pular.
        let _ = s.key(false);
        assert!(s.busy && !s.wants_close(), "fecha só depois de gravar");
        let _ = s.update(Msg::Skipped(Err("disco cheio".into())));
        assert!(!s.busy && !s.wants_close() && !s.report[0].ok, "com erro, fica aberta e mostra o motivo");
        let _ = s.update(Msg::Skipped(Ok(())));
        assert!(s.wants_close());
        // E o que ele grava: só `setup`.
        let dir = std::env::temp_dir().join(format!("setup-skip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        frog_devland_config::ensure_defaults(&dir, frog_devland_config::TEST_MCP_PORT, "").unwrap();
        let before = frog_devland_config::load(&dir).unwrap();
        write_skip(&dir).unwrap();
        let mut after = frog_devland_config::load(&dir).unwrap();
        assert_eq!(after.config.setup, SETUP_VERSION);
        after.config.setup = before.config.setup;
        assert_eq!(after, before, "nada além de `setup`");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn skip_without_applying_restores_the_language() {
        let _g = lock();
        frog_devland_i18n::set(Lang::En);
        let mut s = review_ready();
        let _ = s.update(Msg::Lang(1));
        assert_eq!(frog_devland_i18n::lang(), Lang::PtBr, "a janela já mostra o escolhido");
        let _ = s.key(false);
        assert!(s.wants_close(), "Revisar: Esc fecha sem gravar");
        assert_eq!(frog_devland_i18n::lang(), Lang::En);
        frog_devland_i18n::set(Lang::PtBr);
    }
}
