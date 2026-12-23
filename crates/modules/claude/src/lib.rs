//! Ilha Agent Land (`module = "agents"`, id interno `claude`): limites e sessões do Claude Code e do Codex
//! (limites do Claude pela status line; sessões dos transcripts, Windows e WSL). Sem timer: vigia de
//! arquivos, um despertador por janela de limite e `window::frames` só enquanto o esqueleto aparece.
mod codex;
mod others;
mod data;
#[cfg(feature = "fixture")]
mod fixture;
mod index;
mod settings;
mod view;
mod watch;

use claude_status::{Status, Window};
use data::{Alerts, Kind, Usage};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::Look;
use iced::{Element, Subscription, Task};
use settings::Line;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use watch::{Burst, Source};

/// Quanto tempo um erro fica na tela.
const ERROR_FOR: std::time::Duration = std::time::Duration::from_secs(8);
/// Intervalo mínimo entre gravações do `index.json` fora das varreduras completas.
const SAVE_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// Leitura do índice que terminou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Varredura do Windows (segue para a do WSL).
    Windows,
    /// Varredura do WSL (fim da completa; traz o WSL visto).
    Wsl,
    /// Só os arquivos apontados (vigia, status line) ou só o resumo (sessões abertas).
    Quick,
}

/// Ligando ou desligando a status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    On,
    Off,
}

/// Onde um erro aparece (perto de quem o causou).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Limits,
    Sessions,
}

/// Mensagens.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Primeira leitura: status, avisos já dados, plano, status line e se o `claude.exe` foi encontrado.
    Started(Option<Box<Status>>, Alerts, Option<String>, Result<Line, String>, bool),
    /// `claude.exe` procurado de novo (o `[dev] claude` mudou).
    Found(bool),
    /// `status.json` relido.
    Status(Option<Box<Status>>),
    /// Plano relido (`.credentials.json`).
    Plan(Option<String>),
    /// Status line do Windows relida.
    Line(Result<Line, String>),
    /// "Tentar de novo": reler o `settings.json`.
    Retry,
    /// Índice lido; o WSL visto só vem na etapa [`Stage::Wsl`].
    Usage(Box<Usage>, Option<WslSide>, Stage),
    /// Sessões do Copilot e do opencode consultadas (`true` = mudaram: resume de novo).
    Others(bool),
    /// Status line do WSL conferida depois de o app mudar de pasta (trocou ou não).
    Followed(Result<bool, String>),
    /// A ponte do MCP da distro já aponta para este app.
    BridgeOk(String),
    /// Arquivos mudaram (vigia).
    Changed(Burst),
    /// "Ligar" → pede confirmação.
    AskTurnOn,
    /// Desistiu de ligar.
    CancelTurnOn,
    /// Confirmou: ligar no Windows (e no WSL).
    TurnOn,
    /// Ligar/desligar terminou: Windows e, se havia, WSL.
    Toggled(Result<(Line, Option<Line>), String>),
    /// Menu "···".
    Menu,
    /// Item do menu (0 = nada).
    Picked(u32),
    /// Retomar a sessão (id).
    Resume(String),
    /// Fixar ou soltar a sessão (id).
    Pin(String),
    /// Erro de uma ação: onde mostrar, título e detalhe (some sozinho).
    Error(Place, &'static str, String),
    ErrorExpired(u64),
    /// Passou o reset desta janela.
    Reset(Kind, i64),
    /// Quadro do esqueleto.
    Frame,
}

/// Claude Code do WSL visto na última leitura (só com a distro rodando).
#[derive(Debug, Clone)]
pub struct WslSide {
    /// `~/.claude` do usuário padrão da distro (pelo `\\wsl.localhost`).
    pub home: PathBuf,
    /// Status line de lá.
    pub line: Result<Line, String>,
}

/// O que a ilha usa da config (`[dev]` e `[agents]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cfg {
    /// `claude.exe` (vazio = procurar).
    pub claude: String,
    /// `codex.exe` (`[agents] codex`; vazio = procurar).
    pub codex: String,
    /// Distro do WSL.
    pub distro: String,
    /// Perfil do Windows Terminal do WSL.
    pub profile: String,
    /// Notificações do Windows ligadas (Opções › Notificações).
    pub notify: bool,
    /// Pastas cujas sessões não entram na lista (o lar do Wooglet: as conversas dele são efêmeras).
    pub hide: Vec<std::path::PathBuf>,
    /// Pastas de transcripts que o vigia ignora (as do lar do Wooglet: reler seria trabalho jogado fora).
    pub skip: Vec<std::path::PathBuf>,
    /// A status line do WSL segue o app noutra pasta (nunca nas capturas nem na instância de teste).
    pub follow: bool,
}

/// Erro na tela.
#[derive(Debug, Clone)]
pub struct Shown {
    n: u64,
    pub place: Place,
    pub title: &'static str,
    pub detail: String,
}

/// Estado da ilha.
#[derive(Default)]
pub struct Claude {
    started: bool,
    cfg: Cfg,
    /// `cfg.hide` já normalizado (feito no `configure`, não a cada leitura).
    hide: std::sync::Arc<[String]>,
    /// WSL da última leitura (`None` = distro parada ou sem Claude Code).
    wsl: Option<WslSide>,
    /// Distro cuja status line já foi conferida nesta sessão (ver `follow_wsl`).
    followed: Option<String>,
    /// Distro cuja ponte do MCP já foi conferida (ver `follow_bridge`).
    bridge_ok: Option<String>,
    status: Option<Status>,
    /// Primeira leitura feita.
    ready: bool,
    plan: Option<String>,
    line: Option<Result<Line, String>>,
    /// Pedindo confirmação para ligar.
    confirm: bool,
    /// Ligando/desligando.
    toggling: Option<Toggle>,
    usage: Option<Usage>,
    /// Uma leitura do índice por vez; o que chega no meio espera em `full`/`pending`.
    indexing: bool,
    /// Varredura completa pendente (início, volta de escondida, rajada grande).
    full: bool,
    /// Última consulta aos CLIs do Copilot e do opencode.
    others_at: Option<std::time::Instant>,
    /// Só a etapa do WSL pendente (a distro mudou).
    wsl_only: bool,
    /// `claude.exe` encontrado (resolvido fora da UI): sem ele, a parte do Claude nos limites some.
    has_claude: bool,
    /// `.jsonl` apontados pendentes (`é do WSL`) e "só resumir" (sessões abertas mudaram).
    pending: Vec<(PathBuf, bool)>,
    resummarize: bool,
    /// Transcript do WSL apontado pela status line (caminho Linux).
    wsl_transcript: Option<String>,
    index: Arc<Mutex<Option<index::Index>>>,
    alerts: Alerts,
    /// Sessões fixadas (ids); compartilhado com as leituras do índice (a poda não as tira).
    pins: Arc<Mutex<Option<Vec<String>>>>,
    /// Reset marcado por janela (um despertador por janela).
    scheduled: [Option<i64>; 2],
    visible: bool,
    dark: bool,
    error: Option<Shown>,
    errors: u64,
    born: Option<std::time::Instant>,
    /// Dados fixos: o "agora" congelado (Unix, s); `Some` desliga as leituras e o relógio de verdade.
    #[cfg(feature = "fixture")]
    frozen: Option<i64>,
    /// Dados fixos: passo do roteiro (ver [`Claude::debug_step`]).
    #[cfg(feature = "fixture")]
    step: usize,
}

/// Passos do roteiro de capturas: base, status line de outro, confirmação de ligar, limites altos com o
/// WSL sem a status line, primeiro uso (nada ainda) e erros (`settings.json` ilegível, ação que falhou).
const STEPS: usize = 6;
/// Passo da confirmação inline de ligar (o único que também vale sem dados fixos).
const STEP_CONFIRM: usize = 2;

/// Roda `f` numa thread curta `devland-io` e entrega a mensagem.
fn bg(f: impl FnOnce() -> Msg + Send + 'static) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name("devland-io".into()).stack_size(512 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        if ok.is_err() {
            return Msg::Error(Place::Limits, t!("Não deu para ler os dados", "Couldn't read the data"), t!("thread indisponível", "thread unavailable").into());
        }
        rx.await.unwrap_or(Msg::Error(Place::Limits, t!("Não deu para ler os dados", "Couldn't read the data"), t!("thread caiu", "thread crashed").into()))
    })
}

/// Toast do Windows numa thread curta.
fn toast(title: String, body: String) {
    let _ = std::thread::Builder::new().name("devland-launch".into()).stack_size(256 * 1024).spawn(move || {
        let _com = frog_devland_win::launch::com_sta();
        if let Err(e) = frog_devland_win::notify::show(&title, &body) {
            eprintln!("[frog-devland] notificação: {e}");
        }
    });
}

/// Sessões do Copilot e do opencode, da última consulta.
static OTHERS: Mutex<Vec<index::Session>> = Mutex::new(Vec::new());

/// Com o índice (carregado na 1ª vez): `f`, grava (sempre com `force`, senão no máximo a cada
/// [`SAVE_EVERY`]) e resume. `codex` = o que reler do Codex. Bloqueia (disco): fora da UI.
fn with_index(shared: &Mutex<Option<index::Index>>, pins: &Mutex<Option<Vec<String>>>, hide: &[String], force: bool, codex: codex::Scan, f: impl FnOnce(&mut index::Index)) -> Usage {
    // Pins lidos do disco antes da 1ª poda (senão uma fixada antiga sairia do índice).
    let pins = pins.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(|| paths::data().map(|d| data::read_pins(&d)).unwrap_or_default()).clone();
    static SAVED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let Some(path) = paths::index() else { return Usage::default() };
    let mut g = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let idx = g.get_or_insert_with(|| index::load(&path));
    idx.keep = pins.iter().cloned().collect();
    f(idx);
    let mut last = SAVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if force || last.is_none_or(|t| t.elapsed() >= SAVE_EVERY) {
        index::save(idx, &path);
        *last = Some(std::time::Instant::now());
    }
    // Codex: relido nas varreduras completas (início, distro trocada, rajada grande; cada etapa, a sua origem), não a
    // cada rajada do vigia.
    static CODEX: Mutex<Option<codex::Cache>> = Mutex::new(None);
    let mut cx = CODEX.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let cx = cx.get_or_insert_with(Default::default);
    cx.refresh(codex);
    let (mut sessions, limits) = cx.all();
    // Copilot e opencode: o que a última consulta trouxe ([`Claude::ask_others`]).
    let others = OTHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    sessions.extend(others.iter());
    let mut u = data::summarize(idx, &sessions, &data::read_live(), data::now(), &pins, hide);
    u.codex = limits;
    u
}

fn read_line() -> Result<Line, String> {
    let p = settings::path().ok_or(t!("pasta do usuário indisponível", "user folder unavailable"))?;
    settings::read(&p).map(|(v, _)| settings::state(&v))
}

use data::paths;

impl Claude {
    /// Config nova. Na primeira vez, lê tudo (status, plano, status line, uso). `visible` = a ilha está à
    /// vista agora (escondida, o índice só é lido quando aparecer).
    pub fn configure(&mut self, cfg: Cfg, visible: bool) -> Task<Msg> {
        let distro_changed = self.cfg.distro != cfg.distro;
        let claude_changed = self.cfg.claude != cfg.claude;
        self.hide = cfg.hide.iter().map(|p| data::norm_cwd(&p.to_string_lossy())).collect();
        self.cfg = cfg;
        if self.started {
            let mut t = Vec::new();
            if claude_changed {
                let exe = self.cfg.claude.clone();
                t.push(bg(move || Msg::Found(nilo::claude_exe(&exe).is_some())));
            }
            // Só a distro mudou: relê só o lado do WSL (nada de varrer o Windows e o Codex de novo).
            if distro_changed {
                self.wsl_only = true;
                t.push(self.drain());
            }
            return Task::batch(t);
        }
        self.started = true;
        self.visible = visible;
        self.born = Some(std::time::Instant::now());
        let exe = self.cfg.claude.clone();
        let first = bg(move || {
            let d = paths::data();
            let status = d.as_deref().and_then(data::read_status).map(Box::new);
            let alerts = d.as_deref().map(data::read_alerts).unwrap_or_default();
            Msg::Started(status, alerts, data::read_plan(), read_line(), nilo::claude_exe(&exe).is_some())
        });
        Task::batch([first, self.reindex()])
    }

    /// Ilha visível (não coberta, tela acesa). Ao voltar: lê o que ficou pendente e dispara resets que
    /// venceram enquanto o PC dormia (o `sleep` não conta a suspensão).
    /// `on` = a ilha está na config (sem ela, nada abre os CLIs dos outros agentes).
    pub fn set_visible(&mut self, v: bool, on: bool) -> Task<Msg> {
        self.visible = v;
        if !v {
            return Task::none();
        }
        let now = data::now();
        let mut t: Vec<Task<Msg>> = [Kind::Session, Kind::Week].into_iter().filter_map(|k| self.scheduled[k as usize].filter(|at| *at <= now).map(|at| Task::done(Msg::Reset(k, at)))).collect();
        t.push(self.drain());
        if on {
            t.push(self.ask_others());
        }
        Task::batch(t)
    }

    /// Tema escuro (menu nativo).
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }

    /// Pede a varredura completa (Windows, depois WSL).
    fn reindex(&mut self) -> Task<Msg> {
        self.full = true;
        self.drain()
    }

    /// "Agora" congelado dos dados fixos (`None` = relógio de verdade, sem leitura bloqueada).
    #[cfg(feature = "fixture")]
    fn frozen_at(&self) -> Option<i64> {
        self.frozen
    }

    /// Sem a feature `fixture`: sempre o relógio de verdade.
    #[cfg(not(feature = "fixture"))]
    fn frozen_at(&self) -> Option<i64> {
        None
    }

    /// Dados fixos ligados (nada de leitura nem de dado vivo).
    fn fixed(&self) -> bool {
        self.frozen_at().is_some()
    }

    /// Agora (Unix, s); congelado com dados fixos.
    fn now(&self) -> i64 {
        self.frozen_at().unwrap_or_else(data::now)
    }

    /// [`data::moment`] para a tela; com dados fixos, em UTC (o mesmo texto em qualquer fuso).
    fn moment(&self, ts: i64, now: i64) -> Option<data::When> {
        #[cfg(feature = "fixture")]
        if self.fixed() {
            return data::moment_in(ts, now, data::utc_time);
        }
        data::moment(ts, now)
    }

    /// Texto de [`Claude::moment`] no idioma atual ("15:30", "ontem 14:30"; vazio sem relógio).
    fn when(&self, ts: i64, now: i64) -> String {
        self.moment(ts, now).map(data::When::text).unwrap_or_default()
    }

    /// Roda o próximo trabalho pendente do índice, se nenhum está em curso e a ilha está à vista.
    fn drain(&mut self) -> Task<Msg> {
        if self.indexing || !self.visible || self.fixed() {
            return Task::none();
        }
        let shared = self.index.clone();
        let pins = self.pins.clone();
        let hide = self.hide.clone();
        if std::mem::take(&mut self.full) {
            // A completa termina pelo WSL: cobre o pedido só do WSL.
            self.wsl_only = false;
            self.pending.clear();
            self.resummarize = false;
            self.indexing = true;
            let others = self.ask_others();
            let scan = bg(move || {
                let Some(home) = paths::claude_home() else { return Msg::Usage(Box::default(), None, Stage::Wsl) };
                Msg::Usage(Box::new(with_index(&shared, &pins, &hide, true, codex::Scan::Windows, |i| index::scan(i, &[(home.join("projects"), false)]))), None, Stage::Windows)
            });
            return Task::batch([scan, others]);
        }
        if std::mem::take(&mut self.wsl_only) {
            self.indexing = true;
            return self.scan_wsl();
        }
        let files = std::mem::take(&mut self.pending);
        let wsl_path = self.wsl_transcript.take();
        if files.is_empty() && wsl_path.is_none() && !std::mem::take(&mut self.resummarize) {
            return Task::none();
        }
        self.indexing = true;
        let distro = self.cfg.distro.clone();
        bg(move || {
            let mut files = files;
            // Transcript do WSL só com a distro rodando (o caminho vem da status line de lá).
            if let Some(p) = wsl_path.and_then(|p| data::wsl::unc(&distro, &p)) {
                files.push((p, true));
            }
            Msg::Usage(Box::new(with_index(&shared, &pins, &hide, false, codex::Scan::Keep, |i| index::read_paths(i, &files))), None, Stage::Quick)
        })
    }

    /// Pergunta as sessões aos CLIs do Copilot e do opencode: no início e ao voltar à tela. A varredura não espera por eles.
    fn ask_others(&mut self) -> Task<Msg> {
        if self.fixed() || self.others_at.is_some_and(|t| t.elapsed() < others::EVERY) {
            return Task::none();
        }
        self.others_at = Some(std::time::Instant::now());
        bg(|| {
            let v = others::read();
            Msg::Others(others::merge(&mut OTHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner), v))
        })
    }

    /// 2ª etapa da varredura: o Claude Code do WSL (pelo `\\wsl.localhost`, bem mais lento na 1ª leitura).
    fn scan_wsl(&self) -> Task<Msg> {
        let shared = self.index.clone();
        let pins = self.pins.clone();
        let hide = self.hide.clone();
        let distro = self.cfg.distro.clone();
        bg(move || {
            // Só com a distro rodando (`user_home` não toca o `\\wsl.localhost` com ela parada).
            let user = data::wsl::user_home(&distro);
            let home = user.as_ref().map(|u| u.join(".claude")).filter(|p| p.is_dir());
            let roots: Vec<_> = home.iter().map(|h| (h.join("projects"), true)).collect();
            let usage = with_index(&shared, &pins, &hide, !roots.is_empty(), codex::Scan::Wsl(&distro, user.as_deref()), |i| index::scan(i, &roots));
            let wsl = home.map(|h| WslSide { line: settings::read(&h.join("settings.json")).map(|(v, _)| settings::state(&v)), home: h });
            Msg::Usage(Box::new(usage), wsl, Stage::Wsl)
        })
    }

    /// App noutra pasta: a nossa status line do WSL segue o exe de agora (uma vez por distro). A do Windows é
    /// conferida no início do app ([`statusline_follow_app`]).
    fn follow_wsl(&mut self) -> Task<Msg> {
        let ours = matches!(self.wsl, Some(WslSide { line: Ok(Line::Ours), .. }));
        if !ours || !self.cfg.follow || self.followed.as_deref() == Some(self.cfg.distro.as_str()) {
            return Task::none();
        }
        let distro = self.cfg.distro.clone();
        self.followed = Some(distro.clone());
        bg(move || {
            // Confere a distro de novo agora (nada toca o `\\wsl.localhost` com ela parada).
            let Some(h) = data::wsl::home(&distro) else { return Msg::Followed(Ok(false)) };
            let r = paths::local().ok_or_else(|| t!("pasta local indisponível", "local folder unavailable").to_string());
            Msg::Followed(r.and_then(|d| settings::follow_app(&d, &h.join("settings.json"), &settings::wsl_tag(&distro), || settings::wsl(&h, &distro).map(|t| t.command))))
        })
    }

    /// App noutra pasta: a ponte do MCP já registrada na distro segue a de agora, uma vez por distro (parada: tenta
    /// na próxima leitura do WSL).
    fn follow_bridge(&mut self) -> Task<Msg> {
        let distro = self.cfg.distro.clone();
        if !self.cfg.follow || distro.is_empty() || self.bridge_ok.as_ref() == Some(&distro) {
            return Task::none();
        }
        bg(move || {
            let Some(d) = data::wsl::user_home(&distro).and_then(|h| nilo::agents_distro(&distro, h)) else { return Msg::Picked(0) };
            match agents::wsl::follow_app(&d, frog_devland_win::app::app_name()) {
                Ok(_) => Msg::BridgeOk(distro),
                Err(e) => Msg::Error(Place::Limits, t!("Não deu para atualizar a ponte do MCP no WSL (Opções › Revisar configuração › Reparar)", "Couldn't update the MCP bridge in WSL (Options › Review settings › Repair)"), e),
            }
        })
    }

    /// Status novo: avisos de faixa (80/95%) e despertadores de reset.
    fn take_status(&mut self, s: Option<Status>) -> Task<Msg> {
        let fresh = s.as_ref().is_some_and(|n| self.status.as_ref().is_none_or(|o| n.at > o.at));
        self.status = s;
        let Some(st) = self.status.clone() else { return Task::none() };
        let now = data::now();
        let mut tasks = Vec::new();
        let mut changed = false;
        for (k, w) in [(Kind::Session, st.five_hour), (Kind::Week, st.seven_day)] {
            let Some(w) = claude_status::live(w, now) else { continue };
            if fresh && let Some(band) = self.alerts.crossed(k, w) {
                if self.cfg.notify {
                    let (t, b) = data::alert_text(k, band, w, data::moment(w.resets_at, now));
                    toast(t, b);
                }
                changed = true;
            }
            tasks.push(self.schedule(k, w));
        }
        if changed {
            let a = self.alerts;
            if let Some(d) = paths::data() {
                let _ = std::thread::Builder::new().name("devland-io".into()).stack_size(128 * 1024).spawn(move || data::write_alerts(&d, &a));
            }
        }
        Task::batch(tasks)
    }

    /// Um despertador por janela: thread dormindo até o reset. Reset novo substitui o marcado (o antigo,
    /// se acordar, é ignorado em `Msg::Reset`).
    fn schedule(&mut self, k: Kind, w: Window) -> Task<Msg> {
        if self.scheduled[k as usize] == Some(w.resets_at) {
            return Task::none();
        }
        self.scheduled[k as usize] = Some(w.resets_at);
        let wait = (w.resets_at - data::now()).max(0) as u64 + 1;
        Task::future(async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            let ok = std::thread::Builder::new().name("devland-wait".into()).stack_size(64 * 1024).spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                let _ = tx.send(());
            });
            if ok.is_err() {
                return None;
            }
            rx.await.ok().map(|()| Msg::Reset(k, w.resets_at))
        })
        .and_then(Task::done)
    }

    fn fail(&mut self, place: Place, title: &'static str, detail: String) -> Task<Msg> {
        self.errors += 1;
        let n = self.errors;
        self.error = Some(Shown { n, place, title, detail });
        Task::future(async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            let _ = std::thread::Builder::new().name("devland-wait".into()).stack_size(64 * 1024).spawn(move || {
                std::thread::sleep(ERROR_FOR);
                let _ = tx.send(());
            });
            let _ = rx.await;
            Msg::ErrorExpired(n)
        })
    }

    /// Liga ou desliga a status line no Windows e, se a distro está rodando agora, no WSL.
    fn toggle(&mut self, t: Toggle) -> Task<Msg> {
        self.confirm = false;
        self.toggling = Some(t);
        let (wsl_seen, distro) = (self.wsl.is_some(), self.cfg.distro.clone());
        bg(move || {
            let r = (|| {
                let d = paths::local().ok_or(t!("pasta local indisponível", "local folder unavailable"))?;
                let win = match t {
                    Toggle::On => settings::turn_on(&d, &settings::windows()?)?,
                    Toggle::Off => settings::turn_off(&d, &settings::path().ok_or(t!("pasta do usuário indisponível", "user folder unavailable"))?, "")?,
                };
                // Confere a distro de novo agora: parada, o WSL fica como está (nada toca o `\\wsl.localhost`).
                let home = if wsl_seen { data::wsl::home(&distro) } else { None };
                let wsl = match home {
                    Some(h) => Some(match t {
                        Toggle::On => settings::turn_on(&d, &settings::wsl(&h, &distro)?)?,
                        Toggle::Off => settings::turn_off(&d, &h.join("settings.json"), &settings::wsl_tag(&distro))?,
                    }),
                    None => None,
                };
                Ok((win, wsl))
            })();
            Msg::Toggled(r)
        })
    }

    /// Atualiza a ilha.
    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        // Dados fixos: leituras vivas que ainda chegam (de antes do `fixture`) não mexem na tela.
        if self.fixed() {
            return Task::none();
        }
        match m {
            Msg::Started(s, a, plan, line, found) => {
                self.ready = true;
                self.has_claude = found;
                self.alerts = a;
                self.plan = plan;
                self.line = Some(line);
                self.take_status(s.map(|b| *b))
            }
            Msg::Status(s) => {
                // Sessão do WSL (não vigiado): lê só o transcript que a status line apontou.
                if let Some(p) = s.as_ref().map(|s| s.transcript.clone()).filter(|p| p.starts_with('/')) {
                    self.wsl_transcript = Some(p);
                }
                let t = self.take_status(s.map(|b| *b));
                Task::batch([t, self.drain()])
            }
            Msg::Plan(p) => {
                self.plan = p;
                Task::none()
            }
            Msg::Found(found) => {
                self.has_claude = found;
                Task::none()
            }
            Msg::Line(l) => {
                self.line = Some(l);
                Task::none()
            }
            Msg::Retry => bg(|| Msg::Line(read_line())),
            Msg::Usage(u, wsl, stage) => {
                self.usage = Some(*u);
                match stage {
                    // Windows já aparece; o WSL soma por cima (o `indexing` continua até o fim).
                    Stage::Windows => return self.scan_wsl(),
                    Stage::Wsl => self.wsl = wsl,
                    Stage::Quick => {}
                }
                self.indexing = false;
                let follow = self.follow_wsl();
                let bridge = if stage == Stage::Wsl { self.follow_bridge() } else { Task::none() };
                Task::batch([follow, bridge, self.drain()])
            }
            Msg::Others(false) => Task::none(),
            Msg::Others(true) => {
                self.resummarize = true;
                self.drain()
            }
            Msg::Changed(b) => {
                let mut t = Vec::new();
                for s in &b.sources {
                    match s {
                        Source::Status => t.push(bg(|| Msg::Status(paths::data().as_deref().and_then(data::read_status).map(Box::new)))),
                        Source::Plan => t.push(bg(|| Msg::Plan(data::read_plan()))),
                        Source::Settings => t.push(bg(|| Msg::Line(read_line()))),
                        // Rajada grande demais (vigia mandou sem caminhos): varre tudo.
                        Source::Transcripts if b.files.is_empty() => self.full = true,
                        Source::Transcripts => {
                            for f in &b.files {
                                // Conversas do Wooglet: fora da lista, nada a ler.
                                if self.cfg.skip.iter().any(|d| f.starts_with(d)) {
                                    continue;
                                }
                                if !self.pending.iter().any(|(p, _)| p == f) {
                                    self.pending.push((f.clone(), false));
                                }
                            }
                        }
                        // Só a bolinha das sessões abertas muda: resume de novo, sem ler transcripts.
                        Source::Live => self.resummarize = true,
                    }
                }
                t.push(self.drain());
                Task::batch(t)
            }
            Msg::AskTurnOn => {
                self.confirm = true;
                Task::none()
            }
            Msg::CancelTurnOn => {
                self.confirm = false;
                Task::none()
            }
            Msg::TurnOn => self.toggle(Toggle::On),
            Msg::BridgeOk(d) => {
                self.bridge_ok = Some(d);
                Task::none()
            }
            Msg::Followed(Ok(_)) => Task::none(),
            Msg::Followed(Err(e)) => self.fail(Place::Limits, t!("Não deu para atualizar a status line do WSL", "Couldn't update the WSL status line"), e),
            Msg::Toggled(r) => {
                let was = self.toggling.take();
                match r {
                    Ok((win, wsl)) => {
                        self.line = Some(Ok(win));
                        if let (Some(w), Some(l)) = (self.wsl.as_mut(), wsl) {
                            w.line = Ok(l);
                        }
                        Task::none()
                    }
                    Err(e) => {
                        let title = if was == Some(Toggle::Off) { t!("Não deu para desligar a status line", "Couldn't turn off the status line") } else { t!("Não deu para ligar a status line", "Couldn't turn on the status line") };
                        self.fail(Place::Limits, title, e)
                    }
                }
            }
            Msg::Menu => {
                let ours = matches!(self.line, Some(Ok(Line::Ours)));
                let items = vec![frog_devland_win::menu::Item::Action { id: 1, label: t!("Desligar da status line do Claude Code", "Disconnect from the Claude Code status line").into(), enabled: ours && self.toggling.is_none() }];
                let dark = self.dark;
                Task::future(async move {
                    let (tx, rx) = iced::futures::channel::oneshot::channel();
                    let ok = std::thread::Builder::new().name("devland-menu".into()).stack_size(256 * 1024).spawn(move || {
                        let _ = tx.send(frog_devland_win::menu::popup(&items, None, dark).unwrap_or(0));
                    });
                    if ok.is_err() {
                        return Msg::Picked(0);
                    }
                    Msg::Picked(rx.await.unwrap_or(0))
                })
            }
            Msg::Picked(1) => self.toggle(Toggle::Off),
            Msg::Picked(_) => Task::none(),
            Msg::Pin(id) => {
                let list = {
                    // Trava só por um instante (as leituras do índice só copiam a lista).
                    let mut g = self.pins.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    // Ainda não lidos do disco: a lista de sessões nem apareceu; nada a fazer.
                    let Some(p) = g.as_mut() else { return Task::none() };
                    if let Some(i) = p.iter().position(|x| *x == id) {
                        p.remove(i);
                    } else if p.len() < data::MAX_PINS {
                        p.push(id);
                    } else {
                        drop(g);
                        return self.fail(Place::Sessions, t!("Não deu para fixar", "Couldn't pin"), fmt(t!("No máximo {} sessões fixadas: solte uma antes.", "At most {} pinned sessions: unpin one first."), &[&data::MAX_PINS]));
                    }
                    p.clone()
                };
                // Na tela já (a releitura pode estar esperando uma varredura longa do WSL).
                if let Some(u) = self.usage.as_mut() {
                    for s in &mut u.sessions {
                        s.pinned = list.contains(&s.id);
                    }
                }
                self.resummarize = true;
                let save = bg(move || match paths::data().ok_or_else(|| t!("pasta de dados indisponível", "data folder unavailable").to_owned()).and_then(|d| data::write_pins(&d, &list)) {
                    Ok(()) => Msg::Picked(0),
                    Err(e) => Msg::Error(Place::Sessions, t!("Não deu para guardar as fixadas", "Couldn't save the pinned sessions"), e),
                });
                Task::batch([save, self.drain()])
            }
            Msg::Resume(id) => {
                let Some(row) = self.usage.as_ref().and_then(|u| u.sessions.iter().find(|s| s.id == id)).cloned() else { return Task::none() };
                let cfg = self.cfg.clone();
                bg(move || {
                    let r = if row.wsl {
                        nilo::agent_resume_wsl(row.kind, &cfg.profile, &cfg.distro, &row.cwd.to_string_lossy(), &row.id)
                    } else {
                        let path = match row.kind {
                            agents::Kind::Claude => cfg.claude.as_str(),
                            agents::Kind::Codex => cfg.codex.as_str(),
                            _ => "",
                        };
                        match nilo::agent_exe(row.kind, path) {
                            Some(exe) => nilo::agent_resume(row.kind, exe, row.cwd.clone(), &row.id, &row.label()),
                            None if row.kind != agents::Kind::Claude => Err(fmt(t!("{} não encontrado: confira se ainda está instalado", "{} not found: check that it is still installed"), &[&row.kind.name()])),
                            None => Err(t!("claude.exe não encontrado: informe o caminho em [dev] claude na config.", "claude.exe not found: set its path in [dev] claude in the config.").into()),
                        }
                    };
                    match r {
                        Ok(()) => Msg::Picked(0),
                        Err(e) => Msg::Error(Place::Sessions, t!("Não deu para retomar a sessão", "Couldn't resume the session"), e),
                    }
                })
            }
            Msg::Error(place, title, e) => {
                // Falha antes da 1ª leitura: sai do esqueleto (senão os quadros nunca param).
                if !self.ready {
                    self.ready = true;
                    self.line.get_or_insert_with(|| Err(e.clone()));
                }
                self.fail(place, title, e)
            }
            Msg::ErrorExpired(n) => {
                if self.error.as_ref().is_some_and(|s| s.n == n) {
                    self.error = None;
                }
                Task::none()
            }
            Msg::Reset(k, at) => {
                if self.scheduled[k as usize] != Some(at) {
                    return Task::none();
                }
                self.scheduled[k as usize] = None;
                if self.alerts.renewed(k, at) {
                    if self.cfg.notify {
                        let what = match k {
                            Kind::Session => t!("Sessão do Claude renovada", "Claude session reset"),
                            Kind::Week => t!("Limite semanal do Claude renovado", "Claude weekly limit reset"),
                        };
                        toast(what.into(), t!("O uso voltou a 0%.", "Usage is back to 0%.").into());
                    }
                    let a = self.alerts;
                    if let Some(d) = paths::data() {
                        let _ = std::thread::Builder::new().name("devland-io".into()).stack_size(128 * 1024).spawn(move || data::write_alerts(&d, &a));
                    }
                }
                // Só redesenha (a barra passa a "renovou").
                Task::none()
            }
            Msg::Frame => Task::none(),
        }
    }

    /// Telas do roteiro de capturas (`debug-shot`): a ilha é uma tela só; os passos mudam o estado.
    pub fn debug_steps(&self) -> usize {
        STEPS
    }

    /// Vai ao passo `i` do roteiro. Os dados de cada passo vêm do `fixture`; sem ele, só a confirmação muda.
    pub fn debug_step(&mut self, i: usize) -> Task<Msg> {
        let i = i.min(STEPS - 1);
        self.confirm = i == STEP_CONFIRM;
        #[cfg(feature = "fixture")]
        {
            self.step = i;
            // Já com dados fixos: refaz o passo (todo cenário é o `base` nesta ilha).
            if self.frozen.is_some() {
                self.fixture("base");
            }
        }
        Task::none()
    }

    /// Fase do brilho do esqueleto e da barra indeterminada (0..1, volta a cada 1,2 s).
    fn phase(&self) -> f32 {
        self.born.map_or(0.0, |b| (b.elapsed().as_secs_f32() / 1.2).fract())
    }

    /// Algo animando: esqueleto (ainda lendo) ou "Ligando…/Desligando…".
    fn animating(&self) -> bool {
        !self.ready || self.line.is_none() || (self.usage.is_none() && self.indexing) || self.toggling.is_some()
    }

    /// Vigia (sempre, com a ilha na grade: os avisos dependem dele) e quadros só animando à vista.
    pub fn subscription(&self) -> Subscription<Msg> {
        let dirs = match (paths::data(), paths::claude_home()) {
            (Some(data), Some(home)) => Some(watch::Dirs { data, home }),
            _ => None,
        };
        Subscription::batch([
            dirs.map_or_else(Subscription::none, |d| Subscription::run_with(d, watch_files)),
            if self.animating() && self.visible { iced::window::frames().map(|_| Msg::Frame) } else { Subscription::none() },
        ])
    }

    /// Tela (ver `view.rs`).
    pub fn view(&self, l: &Look) -> Element<'_, Msg> {
        view::view(self, l)
    }
}

/// Vigia → `Msg::Changed`.
fn watch_files(d: &watch::Dirs) -> impl iced::futures::Stream<Item = Msg> + use<> {
    use iced::futures::{SinkExt, StreamExt};
    let d = d.clone();
    iced::stream::channel(4, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        let _keep = match watch::spawn(d, move |b| {
            let _ = tx.unbounded_send(b);
        }) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("[frog-devland] claude: vigia indisponível: {e}");
                return;
            }
        };
        while let Some(b) = rx.next().await {
            if out.send(Msg::Changed(b)).await.is_err() {
                break;
            }
        }
    })
}

/// Exe da status line, que vai no pacote ao lado do app.
pub const STATUSLINE_EXE: &str = claude_status::EXE;

/// Status line do Claude Code no Windows, para o assistente de configuração: como está hoje. Bloqueia (disco).
pub fn statusline_state() -> Result<settings::Line, String> {
    read_line()
}

/// Início do app: a nossa status line do Windows, se for de outra pasta (versão nova), passa a apontar para o
/// exe de agora. Devolve se trocou. Bloqueia (disco).
pub fn statusline_follow_app() -> Result<bool, String> {
    let local = data::paths::local().ok_or(t!("pasta de dados indisponível", "data folder unavailable"))?;
    let path = settings::path().ok_or(t!("pasta do usuário indisponível", "user folder unavailable"))?;
    settings::follow_app(&local, &path, "", || settings::windows().map(|t| t.command))
}

/// Liga a nossa status line no Claude Code do Windows (backup e a anterior guardada, como na ilha). Bloqueia.
pub fn statusline_on() -> Result<(), String> {
    let local = data::paths::local().ok_or(t!("pasta de dados indisponível", "data folder unavailable"))?;
    settings::turn_on(&local, &settings::windows()?).map(|_| ())
}

/// Desliga a nossa status line no Claude Code do Windows (volta a anterior, se havia). Bloqueia.
pub fn statusline_off() -> Result<(), String> {
    let local = data::paths::local().ok_or(t!("pasta de dados indisponível", "data folder unavailable"))?;
    let path = settings::path().ok_or(t!("pasta do usuário indisponível", "user folder unavailable"))?;
    settings::turn_off(&local, &path, "").map(|_| ())
}

/// Pasta do usuário da distro em UNC, só com ela rodando (para o assistente). Bloqueia.
pub use data::wsl::user_home as wsl_user_home;
/// Estado da status line do Claude Code no Windows (ver [`statusline_state`]).
pub use settings::Line as StatusLine;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn vigia_ignora_as_conversas_do_wooglet() {
        let mut c = Claude { cfg: Cfg { skip: vec![PathBuf::from(r"C:\u\.claude\projects\C--u-swamp")], ..Cfg::default() }, ..Claude::default() };
        let files = vec![PathBuf::from(r"C:\u\.claude\projects\C--u-swamp\a.jsonl"), PathBuf::from(r"C:\u\.claude\projects\C--p-site\b.jsonl")];
        let _ = c.update(Msg::Changed(watch::Burst { sources: vec![watch::Source::Transcripts], files }));
        assert_eq!(c.pending.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(), vec![PathBuf::from(r"C:\u\.claude\projects\C--p-site\b.jsonl")]);
    }
}
