//! A ilha Swamp Land (`module = "swamp"`). Contrato: `MODULES.md`; tela: `docs/DESIGN.md` (Swamp Land);
//! sapo: `docs/swamp/BIBLIA.md`; processo: ADR 0004. Sem polling: a sessão chega por stream, o sapo por um
//! relógio que dorme até o próximo prazo. Com a ilha oculta o sapo para (o `claude`, se aberto, segue até
//! o prazo do sono).

use crate::chat::{Beat, Card, Chat, Item};
use std::collections::HashMap;
use crate::mascot::{Activity, Mascot};
use crate::proto::{self, Event};
use crate::session::{Out, Session, Spec};
use crate::sprite::{self, Sprite};
use crate::{home, view};
use frog_devland_i18n::{decimal, fmt, m, t};
use frog_devland_ui::Look;
use iced::widget::{canvas::Cache, markdown, text_editor};
use iced::{Element, Subscription, Task};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

/// Sem conversa por este tempo, o Wooglet guarda no diário o que importa (com ≥ 3 turnos) e vai dormir.
const SLEEP_AFTER: Duration = Duration::from_secs(if cfg!(test) { 20 } else { 20 * 60 });
/// Barra da ação em andamento: um passo a cada… (4 por segundo, por prazo), só nos primeiros `BAR_FOR`.
const BAR_STEP: Duration = Duration::from_millis(250);
const BAR_FOR: Duration = Duration::from_secs(30);
/// As teclas e cliques de aprovação esperam isto depois que o cartão aparece.
const CARD_GUARD: Duration = Duration::from_millis(300);
/// O diário de antes de dormir tem este tempo; depois, o processo fecha assim mesmo.
const DIARY_MAX: Duration = Duration::from_secs(if cfg!(test) { 10 } else { 120 });
/// A conversa mostra no máximo estes itens.
pub(crate) const SHOWN: usize = 150;

/// Títulos dos problemas que a ilha sabe limpar quando a situação muda.
pub(crate) const SPAWN_PROBLEM: &str = "Não achei o Claude Code";
pub(crate) const BYPASS_PROBLEM: &str = "Sem pedir permissão";
pub(crate) const LAR_PROBLEM: &str = "Não deu para montar o lar";

/// Título do problema na tela (os títulos acima são a identidade do problema, em pt-BR).
pub(crate) fn problem_title(title: &str) -> &str {
    match title {
        SPAWN_PROBLEM => t!(SPAWN_PROBLEM, "Couldn't find Claude Code"),
        BYPASS_PROBLEM => t!(BYPASS_PROBLEM, "Not asking for permission"),
        LAR_PROBLEM => t!(LAR_PROBLEM, "Couldn't set up the home folder"),
        o => o,
    }
}

/// O modo de permissão como aparece no cabeçalho e no `/status`.
pub(crate) fn mode_label(mode: &str) -> &'static str {
    match mode {
        "acceptEdits" => t!("Aceitar edições", "Accept edits"),
        "plan" => t!("Plano", "Plan"),
        "auto" => "Auto",
        _ => t!("Padrão", "Default"),
    }
}

/// Comandos com resposta nativa na ilha (aparecem na lista do `/` com esta descrição, em pt-BR e inglês).
const NATIVE: [(&str, &str, &str); 12] = [
    ("/model", "Trocar o modelo", "Change the model"),
    ("/permissions", "Modo de permissão", "Permission mode"),
    ("/mcp", "Servidores MCP e o estado de cada um", "MCP servers and their status"),
    ("/status", "Versão, modelo, modo e custo", "Version, model, mode and cost"),
    ("/cost", "Custo desta conversa", "Cost of this conversation"),
    ("/usage", "Custo e onde ver os limites", "Cost and where to see limits"),
    ("/memory", "Abrir a memória do Wooglet", "Open Wooglet's memory"),
    ("/compact", "Resumir a conversa (guardar a memória)", "Summarize the conversation (save memory)"),
    ("/clear", "Conversa nova", "New conversation"),
    ("/resume", "Sobre as conversas de outros dias", "About conversations from other days"),
    ("/help", "O que dá para fazer aqui", "What you can do here"),
    ("/exit", "Mandar dormir", "Put to sleep"),
];

/// `NATIVE` no idioma atual.
fn native_list() -> Vec<(String, String)> {
    NATIVE.iter().map(|&(c, pt, en)| (c.to_string(), t!(pt, en).to_string())).collect()
}

/// Comandos que no terminal só abrem uma tela interativa: a ilha avisa em vez de ficar em silêncio.
const TERMINAL_ONLY: [&str; 14] = ["/agents", "/hooks", "/config", "/settings", "/ide", "/login", "/logout", "/doctor", "/terminal-setup", "/vim", "/theme", "/export", "/add-dir", "/install-github-app"];

/// O Wooglet (sprite embutido; testado em `tests/sprites.rs`).
pub fn sprite() -> &'static Sprite {
    static S: OnceLock<Sprite> = OnceLock::new();
    S.get_or_init(|| sprite::parse(crate::WOOGLET).expect("sprite embutido válido"))
}

/// O que a ilha usa da config.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cfg {
    /// `claude.exe` (`[dev] claude`; vazio = procurar no PATH).
    pub claude: String,
    /// Porta do MCP do Devland (`None` = desligado).
    pub mcp_port: Option<u16>,
    /// Token do MCP (`[mcp] token`, só com o MCP ligado; vazio = sem). Mudou = o `mcp.json` é regravado.
    pub mcp_token: String,
    /// Lar escolhido (`[swamp] home`; vazio = o padrão, ver [`crate::home::effective_dir`]).
    pub home: String,
}

/// A sessão viva, vinda do stream da assinatura.
#[derive(Clone)]
pub struct Link(Arc<Mutex<Session>>);

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Link")
    }
}

impl Link {
    fn send(&self, line: String) {
        if let Ok(s) = self.0.lock() {
            s.send(line);
        }
    }

    fn kill(&self) {
        if let Ok(s) = self.0.lock() {
            s.kill();
        }
    }
}

/// Menus nativos do cabeçalho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// Modo de permissão.
    Mode,
    /// Modelo.
    Model,
    /// ⋯ (nova conversa, diário, pasta, dormir).
    More,
    /// Servidores MCP (o `/mcp`).
    Mcp,
}

/// O lar pronto (vem da thread `devland-io`).
#[derive(Debug, Clone)]
pub struct Ready {
    lar: PathBuf,
    app: PathBuf,
    mcp: bool,
    claude: Option<PathBuf>,
    resume: Option<String>,
}

/// Qual fala está sendo selecionada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelKey {
    /// Do Wooglet (id da fala).
    Woo(u64),
    /// Do usuário (índice no chat).
    User(usize),
}

/// Mensagens da ilha (sessão, relógio, cartões, menus, caixa de texto).
#[derive(Debug, Clone)]
pub enum Msg {
    /// Lar instalado (e a sessão de hoje para continuar), ou o erro.
    Lar(Result<Ready, String>),
    /// O processo subiu (geração da sessão, canal).
    Connected(u64, Link),
    /// Linha do stream, ou o fim (geração da sessão, evento).
    Session(u64, Out),
    /// Não deu para subir o `claude`.
    SpawnFailed(u64, String),
    /// O lar não passou na conferência antes de subir (ex.: um `settings.json` estranho no `.claude`).
    Blocked(u64, String),
    /// O relógio do sapo está pronto (canal de prazos).
    Clock(mpsc::Sender<Option<Instant>>),
    /// Prazo do relógio.
    Tick,
    /// Edição na caixa de texto.
    Edit(text_editor::Action),
    /// Clique na caixa de texto: pede o teclado.
    Focus,
    /// Enter: manda, responde a pergunta ou pede ajuste no plano (conforme o cartão pendente).
    Send,
    /// Esc: limpa `/` > recusa o cartão > interrompe.
    Escape,
    /// Interromper o turno.
    Stop,
    /// Aprovar (com `always`: grava as regras filtradas do cartão).
    Allow { id: String, always: bool },
    /// Recusar.
    Deny(String),
    /// Aprovar o plano (com `Some("acceptEdits")`: edições automáticas) ou pedir ajuste (`None`).
    Plan { id: String, mode: Option<&'static str>, approve: bool },
    /// Opção da pergunta `q` (multisseleção alterna).
    Pick { id: String, q: usize, label: String, multi: bool },
    /// Responder a pergunta.
    Answer(String),
    /// Segurar (comando perigoso): começo, fim e quadros.
    HoldPress(String),
    HoldEnd,
    HoldFrame(Instant),
    /// Abrir um menu do cabeçalho / item escolhido.
    Open(Menu),
    Picked(Menu, Option<u32>),
    /// "Tirar" da fila (a posição e o texto: o histórico pode ter mudado desde a tela).
    Unqueue(usize, String),
    /// Comando `/` escolhido na lista (vai para a caixa).
    Slash(String),
    /// Setas na lista do `/`.
    SlashMove(i32),
    /// Enter na lista do `/`: usa o comando marcado.
    SlashGo(String),
    /// Sugestão do 1º uso: vai para a caixa.
    Fill(String),
    /// Link do Markdown.
    Url(markdown::Uri),
    /// Seleção numa fala (arrastar, duplo clique, Ctrl+A; o Ctrl+C o editor faz sozinho).
    Select(SelKey, iced::widget::text_editor::Action),
    /// Clique no sapo: carinho (corações).
    Pet,
    /// Clique no sapo dormindo.
    Wake,
    /// Reabrir depois de o processo sair sozinho.
    Reopen,
    /// Desfazer o "Sempre permitir" do aviso `index`.
    UndoRules(usize),
    /// O Desfazer gravou (ou não) o `settings.local.json` (as regras identificam o aviso).
    Undone(Vec<String>, Result<(), String>),
    /// "Tentar de novo" num aviso de problema (procura o Claude e o lar outra vez).
    Retry,
    /// "Ver o plano inteiro" / lista de tarefas.
    PlanToggle,
    TodosToggle,
    /// `sessao.json` gravado.
    Saved,
    /// Escala do monitor da ilha (a cena arredonda no pixel físico); vem do app ao abrir e a cada `Rescaled`.
    Scale(f32),
}

/// Bytes novos que fazem a fala em stream ser refeita (sem linha nova no meio).
const STREAM_STEP: usize = 160;

/// No stream, a fala ainda não é refeita: pouco texto novo e sem linha nova. O passo cresce com a fala (um
/// oitavo dela), para uma resposta longa não ser refeita a cada linha. Puro.
fn stream_wait(built: usize, text: &str) -> bool {
    let fresh = &text[built..];
    let step = STREAM_STEP.max(built / 8);
    fresh.len() < step && (!fresh.contains('\n') || built > STREAM_STEP * 8)
}

/// Uma fala do Wooglet já pronta para selecionar (Markdown leve; refeita quando cresce), pelo id da fala.
struct Md {
    len: usize,
    sel: crate::selectable::Sel,
}

/// Estado da ilha.
pub struct Swamp {
    cfg: Cfg,
    started: bool,
    pub(crate) lar: Option<PathBuf>,
    app: Option<PathBuf>,
    mcp: bool,
    claude: Option<PathBuf>,
    reduced: bool,
    /// Desde quando a barra anima (para depois de `BAR_FOR`).
    bar_since: Option<Instant>,
    /// O próximo passo da barra.
    bar_next: Option<Instant>,
    /// Quantas podas do histórico o Markdown já acompanhou.
    md_pruned: u64,
    /// O último prazo mandado ao relógio (`None` = nada mandado; o mesmo de novo não acorda a thread).
    sent_at: Option<Option<Instant>>,
    /// Aprovou o plano "com edições automáticas": volta ao Padrão no fim do turno.
    revert_mode: bool,
    pub(crate) problem: Option<(String, String)>,
    resume: Option<String>,
    /// Sessão pedida (a assinatura sobe o processo).
    want: bool,
    generation: u64,
    link: Option<Link>,
    /// Linhas esperando o processo subir.
    pending: Vec<String>,
    /// Falas do turno que ainda não tiveram resposta nenhuma (voltam para a fila se a sessão fechar).
    unsent: Vec<String>,
    /// ⋯ › Guardar no diário pedido no meio de um turno: vai quando ele acabar.
    diary_next: bool,
    /// O modo mudou com a sessão subindo: vai ao conectar.
    mode_changed: bool,
    /// Identifica o relógio (muda em `shutdown`).
    clock_epoch: u64,
    /// "Nova conversa": a de hoje, gravada no disco, não volta.
    fresh: bool,
    clock: Option<mpsc::Sender<Option<Instant>>>,
    t0: Instant,
    pub(crate) mascot: Mascot,
    pub(crate) scene: Cache,
    /// O lago depois do sprite (refeito só com tema e escala; o tamanho o iced já refaz).
    pub(crate) pond: Cache,
    /// Corações do carinho no ar (posição em pixel da cena), lidos do mascot a cada `refresh_scene`.
    pub(crate) hearts: Vec<(u16, u16, bool)>,
    pub(crate) chat: Chat,
    md: HashMap<u64, Md>,
    /// Falas do usuário selecionáveis, pelo índice no chat.
    users: HashMap<usize, crate::selectable::Sel>,
    /// O plano pendente em Markdown: (pedido, resumo de 8 linhas, inteiro).
    plan_md: Option<(String, markdown::Content, markdown::Content)>,
    /// Uma fala foi clicada: a ilha pede o teclado (para o Ctrl+C chegar).
    sel_focus: bool,
    pub(crate) composer: text_editor::Content,
    pub(crate) focused: bool,
    visible: bool,
    pub(crate) dark: bool,
    /// Escala do monitor (1,25 = 125%).
    pub(crate) scale: f32,
    /// A cor de destaque com que a cena foi desenhada.
    accent: iced::Color,
    pub(crate) models: Vec<(String, String)>,
    pub(crate) commands: Vec<(String, String)>,
    pub(crate) version: Option<String>,
    pub(crate) outdated: bool,
    ids: u64,
    init_id: String,
    pub(crate) picks: BTreeMap<(String, usize), Vec<String>>,
    pub(crate) hold: Option<frog_devland_ui::hold::Hold<String>>,
    pub(crate) plan_open: bool,
    /// O resumo do plano cortou algo.
    plan_cut: bool,
    /// Quando o cartão pendente apareceu (as teclas 1/2 esperam 300 ms).
    card_since: Option<Instant>,
    /// Foco da caixa no passo atual do roteiro de capturas (`debug_step`).
    debug_focus: Option<bool>,
    /// Corações parados no passo atual do roteiro de capturas (o da conversa vazia), para a foto mostrá-los.
    #[cfg(feature = "fixture")]
    debug_hearts: bool,
    /// Dados fixos das capturas: ações e sessão desligadas.
    fixed: bool,
    /// Recarregar a sessão no fim do turno (depois de um Desfazer).
    reload_pending: bool,
    /// Desde quando o diário de antes de dormir está rodando (até o turno acabar, mesmo com o sono cancelado).
    diary_since: Option<Instant>,
    /// Por que dormiu e se o diário terminou (o aviso de dormindo diz a verdade).
    pub(crate) slept: Option<(SleepWhy, bool)>,
    /// Linha marcada na lista do `/`.
    pub(crate) slash_sel: usize,
    /// Servidores MCP do `system/init` (nome, estado), para o `/mcp`.
    mcp_servers: Vec<(String, String)>,
    /// `NATIVE` em `String` (a lista do `/` mistura com os comandos do Claude).
    native_cmds: Vec<(String, String)>,
    /// O idioma em que `native_cmds` foi montado (refeito no `configure` se mudou).
    native_lang: frog_devland_i18n::Lang,
    pub(crate) todos_open: bool,
    pub(crate) exited: bool,
    pub(crate) sleeping: bool,
    /// Dormindo depois de guardar o dia (turno oculto em andamento).
    going_to_sleep: bool,
    pub(crate) turns: u32,
    last_seen: Instant,
    pub(crate) bar: f32,
    saved_id: String,
}

impl Default for Swamp {
    fn default() -> Self {
        let t0 = Instant::now();
        Swamp {
            cfg: Cfg::default(),
            started: false,
            lar: None,
            app: None,
            mcp: false,
            claude: None,
            reduced: false,
            bar_since: None,
            bar_next: None,
            md_pruned: 0,
            sent_at: None,
            revert_mode: false,
            problem: None,
            resume: None,
            want: false,
            generation: 0,
            link: None,
            pending: Vec::new(),
            unsent: Vec::new(),
            diary_next: false,
            mode_changed: false,
            clock_epoch: 0,
            fresh: false,
            clock: None,
            t0,
            mascot: Mascot::new(0, seed()),
            scene: Cache::new(),
            pond: Cache::new(),
            hearts: Vec::new(),
            chat: Chat::default(),
            md: HashMap::new(),
            users: HashMap::new(),
            plan_md: None,
            sel_focus: false,
            composer: text_editor::Content::new(),
            focused: false,
            visible: true,
            dark: true,
            scale: 1.0,
            accent: iced::Color::TRANSPARENT,
            models: Vec::new(),
            commands: Vec::new(),
            version: None,
            outdated: false,
            ids: 0,
            init_id: String::new(),
            picks: BTreeMap::new(),
            hold: None,
            plan_open: false,
            plan_cut: false,
            card_since: None,
            reload_pending: false,
            diary_since: None,
            slept: None,
            slash_sel: 0,
            mcp_servers: Vec::new(),
            native_cmds: native_list(),
            native_lang: frog_devland_i18n::lang(),
            todos_open: false,
            exited: false,
            sleeping: false,
            going_to_sleep: false,
            turns: 0,
            last_seen: t0,
            bar: 0.0,
            debug_focus: None,
            #[cfg(feature = "fixture")]
            debug_hearts: false,
            fixed: false,
            saved_id: String::new(),
        }
    }
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

/// Roda `f` numa thread curta `devland-io` e entrega a mensagem.
fn bg(f: impl FnOnce() -> Msg + Send + 'static) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name("devland-io".into()).stack_size(512 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        if ok.is_err() {
            return Msg::Lar(Err(t!("thread indisponível", "thread unavailable").into()));
        }
        rx.await.unwrap_or(Msg::Lar(Err(t!("thread caiu", "thread crashed").into())))
    })
}

/// Abre pasta ou link pelo Windows (ShellExecute, com COM STA numa thread curta).
fn shell_open(t: frog_devland_win::launch::Target) {
    let _ = std::thread::Builder::new().name("devland-launch".into()).stack_size(256 * 1024).spawn(move || {
        let _com = frog_devland_win::launch::com_sta();
        if let Err(e) = frog_devland_win::launch::launch(&t) {
            eprintln!("[frog-devland] swamp: abrir: {e}");
        }
    });
}

/// Onde a ilha guarda a sessão do dia: `%LOCALAPPDATA%\<app>\swamp\sessao.json`.
fn day_file() -> Option<PathBuf> {
    crate::home::app_dir().map(|d| d.join("sessao.json"))
}

fn today() -> String {
    let (y, m, d) = frog_devland_win::system::today();
    format!("{y:04}-{m:02}-{d:02}")
}

/// A sessão de hoje (um dia, uma sessão: a do dia anterior é apagada; o que importava fica no diário).
fn read_day() -> Option<String> {
    day_id(&std::fs::read_to_string(day_file()?).ok()?, &today())
}

/// O id guardado em `text`, se for do dia `today` e válido (vazio = [`forget_day`]). Puro.
fn day_id(text: &str, today: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    (v.get("dia")?.as_str()? == today).then(|| v.get("id")?.as_str().map(str::to_string)).flatten().filter(|id| nilo::session_id_ok(id))
}

/// O que vai em `sessao.json`. Puro.
fn day_text(id: &str, today: &str) -> String {
    serde_json::json!({"dia": today, "id": id}).to_string()
}

fn write_day(id: &str) {
    let Some(f) = day_file() else { return };
    if let Some(dir) = f.parent()
        && nilo::limpeza::real_dir(dir).is_ok()
    {
        let _ = nilo::limpeza::write_if_changed(&f, &day_text(id, &today()));
    }
}

/// A conversa de hoje deixou de valer: não volta nem se o app reiniciar antes da 1ª resposta da nova.
fn forget_day() -> Task<Msg> {
    bg(|| {
        write_day("");
        Msg::Saved
    })
}

/// Passos do roteiro de capturas.
const STEPS: usize = 8;

/// Por que o Wooglet foi dormir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SleepWhy {
    /// 20 min sem conversa.
    Idle,
    /// Você mandou (⋯ › Mandar dormir, `/exit`).
    Asked,
    /// O diário passou do prazo: dormiu sem terminar.
    Stuck,
    /// Um cartão (aprovação, pergunta ou plano) esperou demais: o pedido foi cancelado.
    Waiting,
}

/// O que mostrar no cabeçalho e a cor da bolinha.
pub(crate) enum Dot {
    Ok,
    Wait,
    Error,
    Off,
}

impl Swamp {
    fn now(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    /// Refaz a cena (quadro novo ou coração do carinho que andou).
    fn refresh_scene(&mut self) {
        self.hearts = self.mascot.hearts(self.now());
        self.scene.clear();
    }

    fn next_id(&mut self, what: &str) -> String {
        self.ids += 1;
        format!("{what}-{}", self.ids)
    }

    /// Aplica a config. A 1ª vez instala o lar (fora da UI).
    pub fn configure(&mut self, cfg: Cfg, visible: bool) -> Task<Msg> {
        // A config pode ter trocado o idioma: a lista do `/` acompanha, e o lar é regravado (vale na próxima sessão).
        let lang = frog_devland_i18n::lang();
        let changed = cfg != self.cfg || lang != self.native_lang;
        if lang != self.native_lang {
            self.native_lang = lang;
            self.native_cmds = native_list();
        }
        self.cfg = cfg;
        self.visible = visible;
        // Chamada barata ao user32 (sem arquivo): relida a cada config, aplicada só se mudou.
        let reduced = !frog_devland_win::system::animations_enabled();
        self.set_reduced(reduced);
        if self.started && !changed {
            return self.reschedule();
        }
        self.started = true;
        let port = self.cfg.mcp_port;
        let token = self.cfg.mcp_token.clone();
        let claude_cfg = self.cfg.claude.clone();
        let home_cfg = self.cfg.home.clone();
        Task::batch([
            bg(move || {
                let r = (|| {
                    let root = home::effective_dir(&home_cfg).ok_or(t!("pasta do lar inválida (precisa ficar dentro da pasta do usuário)", "invalid home folder (it must be inside your user folder)"))?;
                    let app = home::app_dir().ok_or(t!("pasta de dados do app", "app data folder"))?;
                    let exe = frog_devland_win::app::exe().map_err(|e| e.to_string())?;
                    let dir = exe.parent().ok_or(t!("pasta do app", "app folder"))?;
                    let hook = dir.join("frog-swamp-hook.exe");
                    let line = dir.join(claude_status::EXE);
                    let notes = nilo::limpeza::notes_dir().ok_or(t!("pasta das notas", "notes folder"))?;
                    let p = home::Params { lang, hook: hook.is_file().then_some(hook.as_path()), statusline: line.is_file().then_some(line.as_path()), mcp_port: port, mcp_token: &token, notes: &notes };
                    home::install(&root, &app, &p)?;
                    // O exe do Claude é procurado aqui (PATH e pastas conhecidas): nunca na thread de UI.
                    Ok::<_, String>(Ready { lar: root, app, mcp: port.is_some(), claude: nilo::claude_exe(&claude_cfg), resume: read_day() })
                })();
                Msg::Lar(r)
            }),
            self.reschedule(),
        ])
    }

    fn set_reduced(&mut self, on: bool) {
        if on != self.reduced {
            self.reduced = on;
            let now = self.now();
            self.mascot.set_reduced(on, now, sprite());
            self.refresh_scene();
        }
    }

    /// Sem janela da ilha (fora da config, fechada ou sem monitor): encerra a sessão e o relógio.
    pub fn shutdown(&mut self) {
        self.close_session();
        self.clock = None;
        self.clock_epoch += 1;
        self.sent_at = None;
        self.started = false;
    }

    /// A ilha apareceu ou sumiu (o sapo para quando some; o prazo do sono continua).
    pub fn set_visible(&mut self, v: bool) -> Task<Msg> {
        self.visible = v;
        self.reschedule()
    }

    /// Tema claro ou escuro e a cor de destaque do Windows (as cores da cena seguem; refaz só se mudou).
    pub fn set_look(&mut self, dark: bool, accent: iced::Color) {
        if dark != self.dark || accent != self.accent {
            self.dark = dark;
            self.accent = accent;
            self.pond.clear();
            self.refresh_scene();
        }
    }

    /// Campo de texto aberto: o app liga o teclado na ilha.
    pub fn keyboard_wanted(&self) -> bool {
        self.focused || self.sel_focus
    }

    /// O app tirou o teclado (clique fora).
    /// Uma fala clicada solta o foco também (sem o cursor piscando, que redesenharia a ilha sem parar).
    pub fn keyboard_lost(&mut self) -> Task<Msg> {
        self.focused = false;
        if std::mem::replace(&mut self.sel_focus, false) {
            iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus())
        } else {
            Task::none()
        }
    }

    /// Pede ao Wooglet (botão da aba Limpeza): vira uma mensagem do usuário (na fila, se ele está ocupado).
    /// Nunca responde um cartão pendente nem apaga o rascunho da caixa.
    pub fn ask(&mut self, text: &str) -> Task<Msg> {
        self.wake();
        self.say(text);
        self.reschedule()
    }

    /// Uma fala do usuário: sai já ou, com turno em andamento, espera na fila. O que ficou na fila de uma
    /// sessão que fechou no meio vai junto, na frente.
    fn say(&mut self, text: &str) {
        self.chat.enqueue(text);
        if !self.chat.busy {
            self.flush_queue();
        }
    }

    /// Manda o que esperava na fila, num turno só. `false` = fila vazia.
    fn flush_queue(&mut self) -> bool {
        let queued = self.chat.take_queued();
        if queued.is_empty() {
            return false;
        }
        self.send_line(proto::user(&queued.join("\n\n")));
        self.unsent = queued;
        self.activity(Activity::Thinking);
        true
    }

    /// Guarda o dia no diário agora, num turno sem fala visível.
    fn save_diary(&mut self) {
        self.chat.hidden_turn();
        self.send_line(proto::user("/diario"));
        self.activity(Activity::Saving);
    }

    /// A conversa guardada não existe mais: começa outra, com a mensagem que esperava.
    fn restart_lost(&mut self) -> Task<Msg> {
        self.close_session();
        self.chat.session_id.clear();
        self.resume = None;
        self.saved_id.clear();
        self.fresh = true;
        self.chat.info(
            t!("Comecei uma conversa nova", "Started a new conversation"),
            t!("A anterior não existe mais no Claude Code. O que foi para o diário continua comigo.", "The previous one no longer exists in Claude Code. What went into the diary is still with me."),
        );
        if !self.flush_queue() {
            self.activity(Activity::Idle);
        }
        Task::batch([forget_day(), self.reschedule()])
    }

    /// Manda o próximo prazo ao relógio. Oculta: só o do sono (o sapo e a barra param).
    fn reschedule(&mut self) -> Task<Msg> {
        let Some(c) = &self.clock else { return Task::none() };
        let mut at: Option<Instant> = None;
        if self.visible {
            at = self.mascot.deadline().map(|ms| self.t0 + Duration::from_millis(ms));
            if self.bar_animating() {
                // Ancorado no último passo: um evento no meio não empurra o próximo.
                let b = *self.bar_next.get_or_insert_with(|| Instant::now() + BAR_STEP);
                at = Some(at.map_or(b, |a| a.min(b)));
            }
        }
        if self.sleep_due().is_some() {
            let s = self.sleep_due().unwrap_or(self.last_seen + SLEEP_AFTER);
            at = Some(at.map_or(s, |a| a.min(s)));
        }
        // Só conta como mandado se a thread recebeu (morta, o próximo `Msg::Clock` recomeça).
        if self.sent_at != Some(at) && c.send(at).is_ok() {
            self.sent_at = Some(at);
        }
        Task::none()
    }

    /// A barra anima só nos primeiros `BAR_FOR` de uma ação (depois fica parada, sem timer).
    fn bar_animating(&self) -> bool {
        self.bar_since.is_some_and(|t| t.elapsed() < BAR_FOR) && self.chat.running()
    }

    /// Muda a atividade; a cena só é refeita se o quadro mudou.
    fn activity(&mut self, a: Activity) {
        // Dormindo, só você acorda ele (`wake`): nenhuma outra atividade mexe no sapo.
        if self.sleeping && a != Activity::Sleeping {
            return;
        }
        let now = self.now();
        let before = self.mascot.frame();
        self.mascot.set_activity(a, now, sprite());
        if self.mascot.frame() != before {
            self.refresh_scene();
        }
    }

    /// Reação na hora (expressão por um instante, depois volta ao que fazia).
    fn emote(&mut self, m: crate::mascot::Mood) {
        if self.sleeping {
            return;
        }
        let now = self.now();
        let before = self.mascot.frame();
        self.mascot.emote(m, now, sprite());
        // Reação guardada para depois (transição, corações no ar) não muda o quadro: a cena fica.
        if self.mascot.frame() != before {
            self.refresh_scene();
        }
    }

    fn send_line(&mut self, line: String) {
        match &self.link {
            Some(l) => l.send(line),
            None => {
                self.pending.push(line);
                self.want = true;
                self.exited = false;
            }
        }
    }

    /// Falas novas ou que cresceram são refeitas inteiras (no stream, a cada linha nova ou a cada `STREAM_STEP`
    /// bytes, proporcional ao tamanho; quando a fala acaba, com tudo, mesmo com o turno seguindo). Só a última
    /// fala cresce: varre de trás até achar uma já em dia.
    fn sync_md(&mut self) {
        // O histórico podou: o Markdown fica só para as falas que a tela ainda pode mostrar (os últimos `SHOWN`).
        // Até a próxima poda ele volta a crescer um pouco (no máximo o que a poda tira, ~50 falas).
        if self.chat.pruned != self.md_pruned {
            self.md_pruned = self.chat.pruned;
            if let Some(first) = self.chat.first_woo_shown(SHOWN) {
                self.md.retain(|id, _| *id >= first);
            }
        }
        let writing = self.chat.writing_id();
        for item in self.chat.items.iter().rev() {
            let Item::Woo { id, text } = item else { continue };
            match self.md.get_mut(id) {
                Some(m) if m.len == text.len() => break,
                // Enquanto é escrita, refaz a fala a cada linha nova ou a cada ~160 bytes (não a cada token). Não
                // para aqui: a anterior pode estar atrasada.
                Some(m) if writing == Some(*id) && stream_wait(m.len, text) => {}
                Some(m) => {
                    m.sel = crate::selectable::Sel::markdown(text);
                    m.len = text.len();
                }
                None => {
                    self.md.insert(*id, Md { len: text.len(), sel: crate::selectable::Sel::markdown(text) });
                }
            }
        }
        self.sync_users();
        let plan = self.chat.items.iter().rev().find_map(|i| match i {
            Item::Card(Card::Plan { ask, plan }) => Some((ask.request_id.as_str(), plan)),
            _ => None,
        });
        match plan {
            Some((id, p)) if self.plan_md.as_ref().is_none_or(|(i, _, _)| i != id) => {
                let short = plan_short(p);
                self.plan_cut = short.ends_with('…');
                self.plan_md = Some((id.to_string(), markdown::Content::parse(&short), markdown::Content::parse(p)));
            }
            Some(_) => {}
            None => self.plan_md = None,
        }
    }

    /// Comando que no terminal abre uma tela (sem ela no `-p`): a ilha responde com menu ou cartão.
    /// `None` = vai para o Claude como sempre.
    fn native_command(&mut self, text: &str) -> Option<Task<Msg>> {
        let mut words = text.split_whitespace();
        let cmd = words.next()?.to_lowercase();
        let arg = words.collect::<Vec<_>>().join(" ").to_lowercase();
        let open = |m: Menu| Some(Task::done(Msg::Open(m)));
        match cmd.as_str() {
            "/model" if !arg.is_empty() => {
                let found = self.models.iter().find(|(v, n)| v.to_lowercase().contains(&arg) || n.to_lowercase().contains(&arg)).map(|(v, _)| v.clone());
                match found {
                    Some(v) => {
                        let rid = self.next_id("model");
                        self.send_line(proto::set_model(&rid, &v));
                        self.chat.model = v;
                    }
                    None => self.chat.info(t!("Modelo não encontrado", "Model not found"), &fmt(t!("Não achei \"{}\". Os modelos aparecem no menu do cabeçalho depois da 1ª mensagem.", "Couldn't find \"{}\". Models show up in the header menu after the first message."), &[&arg])),
                }
                Some(Task::none())
            }
            "/model" => open(Menu::Model),
            "/permissions" | "/mode" => open(Menu::Mode),
            "/mcp" => open(Menu::Mcp),
            "/status" | "/cost" | "/usage" => {
                let v = self.version.clone().unwrap_or_else(|| "?".into());
                let mode = mode_label(&self.chat.mode);
                let ok = self.mcp_servers.iter().filter(|(_, s)| s == "connected").count();
                let cost = format!("US$ {}", decimal(self.chat.cost_usd, 2));
                let model = match self.models.iter().find(|(v, _)| v != "default" && self.chat.model.contains(v.as_str())) {
                    Some((_, name)) => name.clone(),
                    None if self.chat.model.is_empty() => t!("o padrão", "the default").to_string(),
                    None => self.chat.model.clone(),
                };
                let total = self.mcp_servers.len();
                let text = fmt(
                    t!(
                        "Claude Code {} · modelo {} · modo {} · {} de {} MCP conectados · esta conversa {}. Os limites do plano ficam na Claude Land.",
                        "Claude Code {} · model {} · mode {} · {} of {} MCP connected · this conversation {}. Plan limits are in Claude Land."
                    ),
                    &[&v, &model, &mode, &ok, &total, &cost],
                );
                self.chat.info(t!("Como estou", "How I'm doing"), &text);
                Some(Task::none())
            }
            "/memory" => {
                if let Some(l) = &self.lar {
                    shell_open(frog_devland_win::launch::Target::Folder(l.join("memoria")));
                }
                Some(Task::none())
            }
            "/exit" | "/quit" => {
                self.go_to_sleep(true);
                Some(self.reschedule())
            }
            "/resume" => {
                self.chat.info(
                    t!("Um dia, uma conversa", "One day, one conversation"),
                    t!("A conversa de hoje continua sozinha quando eu acordo. Das de outros dias, o que importava ficou no diário (/memory).", "Today's conversation picks up on its own when I wake up. From other days, what mattered is in the diary (/memory)."),
                );
                Some(Task::none())
            }
            "/help" => {
                self.chat.info(
                    t!("O que dá para fazer aqui", "What you can do here"),
                    t!(
                        "Escreva normal ou use / para os comandos. Na ilha: /model, /permissions (ou Shift+Tab), /mcp, /status, /memory, /compact, /clear (conversa nova), /exit (dormir). Clique em mim para um carinho.",
                        "Just type, or use / for commands. On the island: /model, /permissions (or Shift+Tab), /mcp, /status, /memory, /compact, /clear (new conversation), /exit (sleep). Click me for a pat."
                    ),
                );
                Some(Task::none())
            }
            c if TERMINAL_ONLY.contains(&c) => {
                let text = fmt(t!("O {} mostra uma tela interativa do Claude Code, que não existe aqui na ilha. Para usar, abra o claude num terminal.", "{} shows an interactive Claude Code screen, which doesn't exist here on the island. To use it, open claude in a terminal."), &[&c]);
                self.chat.info(t!("Esse abre uma tela do terminal", "That one opens a terminal screen"), &text);
                Some(Task::none())
            }
            _ => None,
        }
    }

    /// Comandos `/` que casam com a 1ª palavra digitada (até 6; vazio = lista fechada).
    pub(crate) fn slash_matches(&self) -> Vec<&(String, String)> {
        self.slash_matches_for(&self.composer.text())
    }

    /// O mesmo, com o texto da caixa já em mãos (a tela pega o texto uma vez só).
    pub(crate) fn slash_matches_for(&self, typed: &str) -> Vec<&(String, String)> {
        match typed.strip_prefix('/') {
            Some(p) if !p.contains(char::is_whitespace) => {
                // Os nativos primeiro; os do Claude depois, sem repetir nome.
                let native = self.native_cmds.iter();
                let theirs = self.commands.iter().filter(|(n, _)| !NATIVE.iter().any(|(m, _, _)| m == n) && !TERMINAL_ONLY.contains(&n.as_str()));
                native.chain(theirs).filter(|(n, _)| n[1..].starts_with(p)).take(6).collect()
            }
            _ => Vec::new(),
        }
    }

    /// A pergunta tem o que responder: cada pergunta com escolha, ou texto na caixa para a única sem escolha.
    pub(crate) fn answer_ready(&self, id: &str) -> bool {
        let Some(ask) = self.ask_of(id) else { return false };
        let n = ask.input["questions"].as_array().map_or(0, Vec::len);
        let open = (0..n).filter(|q| self.picks.get(&(id.to_string(), *q)).is_none_or(Vec::is_empty)).count();
        open == 0 || (open == 1 && !self.composer.text().trim().is_empty())
    }

    /// O plano é maior que o resumo (mostra "Ver o plano inteiro").
    pub(crate) fn plan_more(&self, id: &str) -> bool {
        self.plan_md.as_ref().is_some_and(|(i, _, _)| i == id) && self.plan_cut
    }

    /// O plano pendente em Markdown (resumo ou inteiro, conforme "Ver o plano inteiro").
    pub(crate) fn plan_md(&self, id: &str) -> Option<&markdown::Content> {
        self.plan_md.as_ref().filter(|(i, _, _)| i == id).map(|(_, short, full)| if self.plan_open { full } else { short })
    }

    pub(crate) fn sel_of(&self, id: u64) -> Option<&crate::selectable::Sel> {
        self.md.get(&id).map(|m| &m.sel)
    }

    /// A fala selecionável do índice `i`, só se ainda for a mesma fala (falha fechado: senão, texto simples).
    pub(crate) fn user_sel(&self, i: usize, text: &str) -> Option<&crate::selectable::Sel> {
        self.users.get(&i).filter(|s| s.same_source(text))
    }

    /// Falas do usuário na tela viram selecionáveis, pelo índice no chat. A que já está certa fica (a seleção
    /// não se perde); índice que mudou de fala (poda, fila, outra conversa) é refeito; o resto sai.
    fn sync_users(&mut self) {
        let skip = self.chat.items.len().saturating_sub(SHOWN);
        let items = &self.chat.items;
        self.users.retain(|i, s| *i >= skip && matches!(items.get(*i), Some(Item::User { text, .. }) if s.same_source(text)));
        for (i, item) in items.iter().enumerate().skip(skip) {
            if let Item::User { text, .. } = item {
                self.users.entry(i).or_insert_with(|| crate::selectable::Sel::plain(text));
            }
        }
    }

    fn ask_of(&self, id: &str) -> Option<proto::Ask> {
        self.chat.items.iter().find_map(|i| match i {
            Item::Card(Card::Tool { ask, .. } | Card::Question { ask } | Card::Plan { ask, .. }) if ask.request_id == id => Some(ask.clone()),
            _ => None,
        })
    }

    fn reply(&mut self, id: &str, line: String) {
        self.send_line(line);
        self.chat.resolve(id);
        // As escolhas da pergunta respondida (ou recusada) não ficam para trás.
        self.picks.retain(|(k, _), _| k != id);
        self.hold = None;
        // Você está aqui: os prazos recomeçam.
        self.last_seen = Instant::now();
        if let Some(t) = self.diary_since.as_mut() {
            *t = self.last_seen;
        }
        self.activity(Activity::Thinking);
    }

    /// Estado do cabeçalho.
    pub(crate) fn status(&self) -> (Dot, &'static str) {
        // Desatualizado é atenção (o aviso fala por ele), não erro: a bolinha fica para problema real.
        if self.problem.is_some() {
            return (Dot::Error, t!("precisa de atenção", "needs attention"));
        }
        if self.sleeping {
            return (Dot::Off, t!("dormindo", "sleeping"));
        }
        if self.chat.retrying() {
            return (Dot::Wait, t!("tentando de novo", "trying again"));
        }
        match self.mascot.activity() {
            Activity::Approval => (Dot::Wait, t!("esperando você", "waiting for you")),
            Activity::Error => (Dot::Error, t!("algo deu errado", "something went wrong")),
            Activity::Thinking => (Dot::Ok, t!("pensando", "thinking")),
            Activity::Tool(_) => (Dot::Ok, t!("trabalhando", "working")),
            Activity::Talking => (Dot::Ok, t!("respondendo", "replying")),
            Activity::Saving => (Dot::Ok, t!("guardando a memória", "saving memory")),
            _ if self.chat.busy => (Dot::Ok, t!("pensando", "thinking")),
            _ => (Dot::Ok, t!("pronto", "ready")),
        }
    }

    fn handle(&mut self, e: Event) -> Task<Msg> {
        if e == Event::LostConversation {
            return self.restart_lost();
        }
        // Ele já respondeu algo a este turno: a mensagem chegou.
        if matches!(e, Event::Thinking | Event::TextDelta { .. } | Event::Assistant { .. } | Event::Ask(_) | Event::Compacted { .. } | Event::Result { .. }) {
            self.unsent.clear();
        }
        if let Event::Reply { request_id, ok: true, body } = &e
            && *request_id == self.init_id
        {
            self.commands = body["commands"].as_array().map(|a| a.iter().map(|c| (format!("/{}", c["name"].as_str().unwrap_or_default()), c["description"].as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
            self.models = body["models"].as_array().map(|a| a.iter().map(|m| (m["value"].as_str().unwrap_or_default().to_string(), m["displayName"].as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
            self.version = body["claude_code_version"].as_str().map(str::to_string);
            self.outdated = self.version.as_deref().and_then(proto::version).is_some_and(|v| v < proto::MIN_CLAUDE);
            if let Some(m) = body["current_permission_mode"].as_str() {
                self.chat.mode = m.to_string();
            }
        }
        if let Event::Compacted { .. } = e {
            self.activity(Activity::Saving);
        }
        if let Event::Ask(_) = &e {
            self.card_since = Some(Instant::now());
        }
        if let Event::Init { mcp, .. } = &e {
            self.mcp_servers.clone_from(mcp);
        }
        let was_busy = self.chat.busy;
        let beat = self.chat.apply(&e);
        self.sync_md();
        if self.chat.mode == "bypassPermissions" {
            // A ilha nunca pede este modo; se vier (config do usuário), avisa: os cartões não aparecem.
            self.problem = Some((BYPASS_PROBLEM.into(), t!("O Claude Code está em bypassPermissions: nada vai passar pela sua aprovação. Troque o modo no cabeçalho.", "Claude Code is in bypassPermissions: nothing will go through your approval. Change the mode in the header.").into()));
        } else if matches!(self.problem, Some((ref t, _)) if t == BYPASS_PROBLEM) {
            self.problem = None;
        }
        let mut tasks = Vec::new();
        let mut finished = None;
        match beat {
            Some(Beat::Activity(a)) => {
                if matches!(a, Activity::Tool(_)) {
                    self.bar_since = Some(Instant::now());
                    self.bar_next = None;
                }
                self.activity(a);
            }
            Some(Beat::Emote(a, mood)) => {
                self.activity(a);
                self.emote(mood);
            }
            Some(Beat::Finished(mood)) => {
                self.turns += 1;
                finished = Some(mood);
            }
            None => {}
        }
        // Fim de turno (bem, com erro ou interrompido): fila, sono, modo do plano.
        if was_busy && !self.chat.busy {
            self.diary_since = None;
            let to_sleep = self.going_to_sleep;
            let diary = std::mem::take(&mut self.diary_next) && !to_sleep;
            if self.reload_pending {
                self.close_session();
            }
            self.last_seen = Instant::now();
            self.bar_since = None;
            if self.revert_mode {
                self.revert_mode = false;
                let rid = self.next_id("mode");
                self.chat.mode = "default".into();
                self.send_line(proto::set_mode(&rid, "default"));
            }
            if diary {
                self.save_diary();
            } else if !to_sleep && self.flush_queue() {
                // A mensagem que esperava já abriu o turno dela (indo dormir, ela fica na fila: ninguém está olhando).
            } else if to_sleep {
                // O diário terminou bem (o turno acabou com resposta) ou não.
                if let Some((_, saved)) = self.slept.as_mut() {
                    *saved = finished.is_some();
                }
                self.fall_asleep();
            } else if let Some(mood) = finished {
                let now = self.now();
                self.mascot.set_mood(mood);
                self.mascot.finish(now, sprite());
                self.refresh_scene();
            }
            if self.chat.session_id != self.saved_id && nilo::session_id_ok(&self.chat.session_id) {
                self.saved_id = self.chat.session_id.clone();
                self.fresh = false;
                let id = self.saved_id.clone();
                tasks.push(bg(move || {
                    write_day(&id);
                    Msg::Saved
                }));
            }
        }
        tasks.push(self.reschedule());
        Task::batch(tasks)
    }

    /// Encerra a sessão; a próxima mensagem continua a mesma conversa (`--resume`) noutro processo. O `Exited`
    /// do que a ilha matou não chega (a assinatura cai junto): a conversa é liberada aqui, senão ficaria
    /// "ocupada" sem ninguém para responder. A fila e o que não chegou a sair vão com a próxima mensagem.
    fn close_session(&mut self) {
        if let Some(l) = self.link.take() {
            l.kill();
        }
        self.want = false;
        self.generation += 1;
        // App recém-aberto, ainda sem conversa: a de hoje, lida do disco, continua valendo.
        if nilo::session_id_ok(&self.chat.session_id) {
            self.resume = Some(self.chat.session_id.clone());
        }
        self.going_to_sleep = false;
        self.diary_since = None;
        self.reload_pending = false;
        self.diary_next = false;
        self.mode_changed = false;
        self.pending.clear();
        self.chat.requeue(&std::mem::take(&mut self.unsent));
        self.bar_since = None;
        self.picks.clear();
        self.hold = None;
        self.chat.abort_running();
        if std::mem::take(&mut self.revert_mode) {
            // As edições automáticas do plano valiam só para aquele turno: a próxima sessão não as herda.
            self.chat.mode = "default".into();
        }
        // A fala cortada aparece até onde chegou.
        self.sync_md();
    }

    /// Quando o processo deve dormir (`None` = não deve): 20 min sem conversa; com um cartão, 20 min contados de
    /// quando ele apareceu ou da sua última resposta; guardando o dia, no máximo `DIARY_MAX`.
    fn sleep_due(&self) -> Option<Instant> {
        self.link.as_ref()?;
        let card = self.chat.pending().is_some();
        if let Some(t) = self.diary_since
            && (self.going_to_sleep || !card)
        {
            return Some(t + DIARY_MAX);
        }
        if card {
            return Some(self.card_since.map_or(self.last_seen, |c| c.max(self.last_seen)) + SLEEP_AFTER);
        }
        (!self.chat.busy).then_some(self.last_seen + SLEEP_AFTER)
    }

    /// Hora de dormir: guarda no diário o que importa num turno oculto (se houve conversa) e depois fecha o
    /// processo. `asked` = você mandou.
    fn go_to_sleep(&mut self, asked: bool) {
        self.slept = Some((if asked { SleepWhy::Asked } else { SleepWhy::Idle }, false));
        if self.link.is_some() && self.turns >= 3 && !self.chat.busy {
            self.going_to_sleep = true;
            self.diary_since = Some(Instant::now());
            self.save_diary();
        } else {
            self.fall_asleep();
        }
    }

    /// Fecha o processo e o sapo pula na água.
    fn fall_asleep(&mut self) {
        self.close_session();
        self.exited = false;
        self.sleeping = true;
        self.activity(Activity::Sleeping);
    }

    /// Você voltou: acorda e, se ele ainda guardava o diário para dormir, desiste do sono (o diário termina, no
    /// mesmo prazo, e a sessão segue aberta).
    fn wake(&mut self) {
        if self.going_to_sleep {
            self.going_to_sleep = false;
            self.slept = None;
        }
        if self.sleeping {
            self.sleeping = false;
            self.activity(Activity::Listening);
        }
        self.last_seen = Instant::now();
    }

    /// Você mexeu na caixa: ele acorda. Com mensagem na fila, segue dormindo até você mandar algo ou "Acordar"
    /// (o botão fica, e dá tempo de corrigir ou tirar a mensagem).
    fn stir(&mut self) {
        if self.sleeping && self.chat.has_queued() {
            self.last_seen = Instant::now();
        } else {
            self.wake();
        }
    }

    /// Aplica uma mensagem; I/O só em tarefas (`devland-io`).
    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        let t = self.update_inner(m);
        // Fala enviada ou tirada da fila fora de um evento da sessão: também vira selecionável.
        self.sync_users();
        t
    }

    fn update_inner(&mut self, m: Msg) -> Task<Msg> {
        // Dados fixos (capturas): só a escala passa; nada sobe processo nem envia mensagem.
        if self.fixed && !matches!(m, Msg::Scale(_)) {
            return Task::none();
        }
        match m {
            Msg::Lar(Ok(r)) => {
                // Sem o lar nada subia: a mensagem que chegou antes dele ainda pode continuar a conversa de hoje.
                let starting = self.want && self.lar.is_some();
                self.lar = Some(r.lar);
                self.app = Some(r.app);
                self.mcp = r.mcp;
                self.claude = r.claude;
                // Com uma conversa na tela (ou subindo), ou uma nova pedida, a de hoje do disco não entra.
                if self.link.is_none() && !starting && !self.fresh && !nilo::session_id_ok(&self.chat.session_id) {
                    self.resume = r.resume;
                }
                // Mensagem que não saiu porque o Claude Code ou o lar falhou: tenta de novo agora.
                if self.link.is_none() && !self.pending.is_empty() {
                    self.want = true;
                }
                if matches!(self.problem, Some((ref t, _)) if t == LAR_PROBLEM) {
                    self.problem = None;
                }
                Task::none()
            }
            Msg::Lar(Err(e)) => {
                self.problem = Some((LAR_PROBLEM.into(), e));
                Task::none()
            }
            // Sessão que a ilha já encerrou: o que ela ainda mandou não vale (soltar o `link` mata o processo).
            Msg::Connected(g, _) | Msg::Session(g, _) | Msg::Blocked(g, _) | Msg::SpawnFailed(g, _) if g != self.generation => Task::none(),
            Msg::Connected(_, link) => {
                // Subiu: o aviso de "não achei o Claude Code" já não vale.
                if matches!(self.problem, Some((ref t, _)) if t == SPAWN_PROBLEM) {
                    self.problem = None;
                }
                self.link = Some(link.clone());
                self.exited = false;
                self.init_id = self.next_id("init");
                link.send(proto::initialize(&self.init_id));
                if std::mem::take(&mut self.mode_changed) {
                    link.send(proto::set_mode(&self.next_id("mode"), &self.chat.mode));
                }
                for l in self.pending.drain(..) {
                    link.send(l);
                }
                self.reschedule()
            }
            Msg::Session(_, Out::Event(e)) => self.handle(e),
            Msg::Session(_, Out::Exited(_)) => {
                let to_sleep = self.going_to_sleep;
                self.close_session();
                if to_sleep {
                    self.fall_asleep();
                } else if !self.sleeping {
                    self.exited = true;
                    self.activity(Activity::Error);
                }
                self.reschedule()
            }
            Msg::Blocked(_, e) => {
                self.want = false;
                self.problem = Some((LAR_PROBLEM.into(), e));
                Task::none()
            }
            Msg::SpawnFailed(_, e) => {
                self.want = false;
                self.problem = Some((SPAWN_PROBLEM.into(), fmt(t!("{}. Instale o Claude Code e entre com a sua conta (claude.com/claude-code).", "{}. Install Claude Code and sign in with your account (claude.com/claude-code)."), &[&e])));
                Task::none()
            }
            Msg::Clock(tx) => {
                self.clock = Some(tx);
                self.sent_at = None;
                self.reschedule()
            }
            Msg::Tick => {
                // A thread do relógio já gastou o prazo: o próximo precisa ser mandado, mesmo se for igual.
                self.sent_at = None;
                if self.visible {
                    let now = self.now();
                    if self.mascot.tick(now, sprite()) {
                        self.refresh_scene();
                    }
                    // A barra anda no passo dela (não a cada quadro do sapo).
                    if self.bar_animating() {
                        if self.bar_next.is_none_or(|t| Instant::now() >= t) {
                            self.bar = (self.bar + 0.15) % 1.0;
                            self.bar_next = Some(Instant::now() + BAR_STEP);
                        }
                    } else {
                        self.bar_next = None;
                    }
                }
                if self.sleep_due().is_some_and(|t| Instant::now() >= t) {
                    if self.going_to_sleep || self.chat.pending().is_some() {
                        // O diário travou, ou um cartão esperou demais sem ninguém: dorme assim mesmo.
                        self.slept = Some((if self.going_to_sleep { SleepWhy::Stuck } else { SleepWhy::Waiting }, false));
                        self.chat.expire_cards();
                        self.fall_asleep();
                    } else if self.diary_since.is_some() {
                        // Você voltou e o diário travou: a sua mensagem segue numa sessão nova.
                        self.close_session();
                        if !self.flush_queue() {
                            self.activity(Activity::Idle);
                        }
                    } else {
                        self.go_to_sleep(false);
                    }
                }
                self.reschedule()
            }
            Msg::Edit(a) => {
                let edit = a.is_edit();
                // Clicar na caixa pede o teclado (o app liga o foco da ilha).
                if matches!(a, text_editor::Action::Click(_) | text_editor::Action::Drag(_)) && !self.focused {
                    self.focused = true;
                    self.stir();
                }
                self.composer.perform(a);
                if edit {
                    self.slash_sel = 0;
                    self.stir();
                    if !self.chat.busy {
                        self.activity(Activity::Listening);
                    }
                }
                // Acordar ou ouvir mudam o prazo do sapo: o relógio precisa saber (senão o acordar fica parado).
                self.reschedule()
            }
            Msg::Focus => {
                self.focused = true;
                self.stir();
                self.reschedule()
            }
            Msg::Fill(t) => {
                self.composer = text_editor::Content::with_text(&t);
                self.composer.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                self.focused = true;
                self.stir();
                self.reschedule()
            }
            Msg::Send => {
                // Pergunta ou plano pendente: o Enter responde / pede ajuste com o texto.
                match self.chat.pending().cloned() {
                    // Só com o que responder (escolha ou texto): Enter vazio não manda resposta vazia.
                    Some(Card::Question { ask }) => return if self.answer_ready(&ask.request_id) { self.update(Msg::Answer(ask.request_id)) } else { Task::none() },
                    Some(Card::Plan { ask, .. }) if !self.composer.text().trim().is_empty() => return self.update(Msg::Plan { id: ask.request_id, mode: None, approve: false }),
                    _ => {}
                }
                let text = self.composer.text().trim().to_string();
                if text.is_empty() {
                    return Task::none();
                }
                self.composer = text_editor::Content::new();
                // Comandos que no terminal abrem uma tela: aqui viram menu ou cartão da ilha (e não mandam a fila: com
                // ela, ele segue dormindo e o "Acordar" fica).
                self.stir();
                if let Some(t) = self.native_command(&text) {
                    return Task::batch([t, self.reschedule()]);
                }
                self.wake();
                if matches!(text.as_str(), "/clear" | "/nova") {
                    return self.update(Msg::Picked(Menu::More, Some(1)));
                }
                // Com um cartão de ferramenta pendente, o texto vira "Não rodar, faça isto".
                // (Nos primeiros 300 ms do cartão, o Enter era da mensagem que já vinha: vai para a fila.)
                if let Some(Card::Tool { ask, .. }) = self.chat.pending().cloned()
                    && self.card_since.is_none_or(|t| t.elapsed() >= CARD_GUARD)
                {
                    let id = ask.request_id.clone();
                    self.chat.user_sent(&text);
                    self.reply(&id, proto::deny(&ask, &text));
                    return self.reschedule();
                }
                self.say(&text);
                if let Some(m) = crate::chat::user_mood(&text) {
                    self.emote(m);
                }
                self.reschedule()
            }
            Msg::Escape => {
                if self.composer.text().starts_with('/') {
                    self.composer = text_editor::Content::new();
                } else if let Some(card) = self.chat.pending().cloned() {
                    let id = match &card {
                        Card::Tool { ask, .. } | Card::Question { ask } | Card::Plan { ask, .. } => ask.request_id.clone(),
                    };
                    return self.update(Msg::Deny(id));
                } else if self.chat.busy {
                    return self.update(Msg::Stop);
                }
                Task::none()
            }
            Msg::Stop => {
                let id = self.next_id("int");
                if let Some(l) = &self.link {
                    l.send(proto::interrupt(&id));
                }
                Task::none()
            }
            Msg::Allow { id, always } => {
                // Tecla ou clique nos primeiros 300 ms do cartão é digitação que já vinha embalada: ignora.
                if self.card_since.is_some_and(|t| t.elapsed() < CARD_GUARD) {
                    return Task::none();
                }
                let rules = match self.chat.pending() {
                    Some(Card::Tool { ask, rules, .. }) if always && ask.request_id == id => rules.clone(),
                    _ => Vec::new(),
                };
                if let Some(ask) = self.ask_of(&id) {
                    self.reply(&id, proto::allow(&ask, ask.input.clone(), &rules));
                    if !rules.is_empty() {
                        self.chat.allowed(crate::chat::rule_strings(&rules));
                    }
                }
                self.reschedule()
            }
            Msg::UndoRules(index) => {
                let rules = self.chat.undo_rules(index);
                let Some(lar) = self.lar.clone() else { return Task::none() };
                if rules.is_empty() {
                    return Task::none();
                }
                bg(move || {
                    let r = remove_rules(&lar, &rules);
                    Msg::Undone(rules, r)
                })
            }
            Msg::Undone(rules, Ok(())) => {
                // O Claude guarda a regra em memória: recarrega a sessão (a mesma conversa) para valer.
                let later = self.chat.busy;
                self.chat.undone(&rules, later);
                if later {
                    self.reload_pending = true;
                } else {
                    // O Claude relê as permissões do lar ao subir de novo.
                    self.close_session();
                }
                self.reschedule()
            }
            Msg::Undone(_, Err(e)) => {
                self.chat.undo_failed(&e);
                Task::none()
            }
            Msg::Deny(id) => {
                if let Some(ask) = self.ask_of(&id) {
                    let why = if ask.tool == "AskUserQuestion" { m!("A pessoa preferiu não responder.", "The person preferred not to answer.") } else { crate::chat::denied() };
                    self.reply(&id, proto::deny(&ask, why));
                    self.emote(crate::mascot::Mood::Envergonhado);
                }
                self.reschedule()
            }
            Msg::Plan { id, mode, approve } => {
                if let Some(ask) = self.ask_of(&id) {
                    if approve {
                        self.reply(&id, proto::allow(&ask, ask.input.clone(), &[]));
                        self.emote(crate::mascot::Mood::Feliz);
                        if let Some(m) = mode {
                            // Vale até o fim deste turno (o plano); depois volta ao Padrão.
                            let rid = self.next_id("mode");
                            self.send_line(proto::set_mode(&rid, m));
                            self.revert_mode = true;
                        }
                    } else {
                        let text = self.composer.text().trim().to_string();
                        self.composer = text_editor::Content::new();
                        let why = if text.is_empty() { m!("Ajuste o plano: a pessoa quer mudanças. Pergunte o que mudar.", "Adjust the plan: the person wants changes. Ask what to change.").to_string() } else { fmt(m!("Ajuste o plano: {}", "Adjust the plan: {}"), &[&text]) };
                        self.reply(&id, proto::deny(&ask, &why));
                    }
                }
                self.plan_open = false;
                self.reschedule()
            }
            Msg::Pick { id, q, label, multi } => {
                self.last_seen = Instant::now();
                let e = self.picks.entry((id, q)).or_default();
                if multi {
                    if let Some(p) = e.iter().position(|x| *x == label) {
                        e.remove(p);
                    } else {
                        e.push(label);
                    }
                } else {
                    *e = vec![label];
                }
                Task::none()
            }
            Msg::Answer(id) => {
                let Some(ask) = self.ask_of(&id) else { return Task::none() };
                if !self.answer_ready(&id) {
                    return Task::none();
                }
                let free = self.composer.text().trim().to_string();
                let qs = ask.input["questions"].as_array().cloned().unwrap_or_default();
                let picked: Vec<(String, String)> = qs
                    .iter()
                    .enumerate()
                    .map(|(i, q)| {
                        let chosen = self.picks.get(&(id.clone(), i)).map(|v| v.join(", ")).unwrap_or_default();
                        let answer = if chosen.is_empty() { free.clone() } else { chosen };
                        (q["question"].as_str().unwrap_or_default().to_string(), answer)
                    })
                    .collect();
                if !free.is_empty() {
                    self.composer = text_editor::Content::new();
                }
                self.picks.retain(|(k, _), _| *k != id);
                self.reply(&id, proto::answers(&ask, &picked));
                self.reschedule()
            }
            Msg::HoldPress(id) => {
                self.hold = Some(frog_devland_ui::hold::Hold::new(id, Instant::now()));
                Task::none()
            }
            Msg::HoldEnd => {
                self.hold = None;
                Task::none()
            }
            Msg::HoldFrame(at) => {
                let done = self.hold.as_mut().is_some_and(|h| h.advance(at));
                if done && let Some(h) = self.hold.take() {
                    return self.update(Msg::Allow { id: h.target, always: false });
                }
                Task::none()
            }
            Msg::Open(menu) => {
                let items = self.menu_items(menu);
                let dark = self.dark;
                Task::future(async move {
                    let (tx, rx) = iced::futures::channel::oneshot::channel();
                    let _ = std::thread::Builder::new().name("devland-menu".into()).stack_size(256 * 1024).spawn(move || {
                        let _ = tx.send(frog_devland_win::menu::popup(&items, None, dark));
                    });
                    Msg::Picked(menu, rx.await.ok().flatten())
                })
            }
            Msg::Picked(_, None) | Msg::Picked(Menu::Mcp, _) => Task::none(),
            Msg::Picked(Menu::Mode, Some(i)) => {
                let mode = ["default", "acceptEdits", "plan", "auto"].get(i as usize - 1).copied().unwrap_or("default");
                self.chat.mode = mode.to_string();
                // A sua escolha vale mais que a volta ao Padrão depois do plano.
                self.revert_mode = false;
                // Sem processo, só anota: a próxima sessão já sobe nesse modo (a que está subindo recebe ao conectar).
                if let Some(l) = self.link.clone() {
                    l.send(proto::set_mode(&self.next_id("mode"), mode));
                } else {
                    self.mode_changed = self.want;
                }
                Task::none()
            }
            Msg::Picked(Menu::Model, Some(i)) => {
                if let Some((value, _)) = self.models.get(i as usize - 1).cloned() {
                    self.stir();
                    let rid = self.next_id("model");
                    self.send_line(proto::set_model(&rid, &value));
                }
                self.reschedule()
            }
            Msg::Picked(Menu::More, Some(i)) => match i {
                // Nova conversa: fecha o processo e começa outra sessão.
                1 => {
                    self.close_session();
                    self.exited = false;
                    self.fresh = true;
                    self.chat = Chat::default();
                    self.md.clear();
                    self.plan_md = None;
                    self.resume = None;
                    self.saved_id.clear();
                    self.activity(Activity::Idle);
                    Task::batch([forget_day(), self.reschedule()])
                }
                2 => {
                    self.wake();
                    if !self.chat.busy {
                        self.save_diary();
                    } else if self.diary_since.is_none() && !std::mem::replace(&mut self.diary_next, true) {
                        self.chat.info(t!("Já guardo no diário", "Saving to the diary soon"), t!("Assim que esta resposta terminar.", "As soon as this reply ends."));
                    }
                    self.reschedule()
                }
                3 => {
                    self.wake();
                    self.say("/compact");
                    self.reschedule()
                }
                4 => {
                    if let Some(l) = &self.lar {
                        shell_open(frog_devland_win::launch::Target::Folder(l.clone()));
                    }
                    Task::none()
                }
                5 => {
                    self.go_to_sleep(true);
                    self.reschedule()
                }
                6 => {
                    // As regras do "Sempre permitir" ficam em `.claude\settings.local.json` do lar.
                    if let Some(l) = &self.lar {
                        shell_open(frog_devland_win::launch::Target::Folder(l.join(".claude")));
                    }
                    Task::none()
                }
                _ => Task::none(),
            },
            Msg::Unqueue(i, text) => {
                if let Some(t) = self.chat.unqueue(i, &text)
                    && self.composer.text().trim().is_empty()
                {
                    self.composer = text_editor::Content::with_text(&t);
                }
                Task::none()
            }
            Msg::SlashMove(d) => {
                let n = self.slash_matches().len();
                if n > 0 {
                    self.slash_sel = (self.slash_sel as i64 + i64::from(d)).rem_euclid(n as i64) as usize;
                }
                Task::none()
            }
            Msg::SlashGo(cmd) => {
                self.composer = text_editor::Content::with_text(&cmd);
                self.slash_sel = 0;
                self.update(Msg::Send)
            }
            Msg::Slash(cmd) => {
                self.slash_sel = 0;
                self.composer = text_editor::Content::with_text(&format!("{cmd} "));
                self.composer.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                Task::none()
            }
            Msg::Select(key, a) => {
                let sel = match key {
                    SelKey::Woo(id) => self.md.get_mut(&id).map(|m| &mut m.sel),
                    SelKey::User(i) => self.users.get_mut(&i),
                };
                // O Ctrl é lido do teclado: a ilha não tem o foco, o iced não sabe dele.
                let open = matches!(a, iced::widget::text_editor::Action::Click(_)) && frog_devland_win::tools::ctrl_down();
                let mut url = None;
                if let Some(s) = sel {
                    s.perform(a);
                    self.sel_focus = true;
                    url = open.then(|| s.url_at_cursor()).flatten();
                }
                match url {
                    Some(u) => self.update(Msg::Url(u)),
                    None => Task::none(),
                }
            }
            Msg::Url(u) => {
                let u = u.to_string();
                if frog_devland_win::launch::web_url_ok(&u) {
                    shell_open(frog_devland_win::launch::Target::Web(u));
                }
                Task::none()
            }
            Msg::Pet => {
                // Dormindo: acorda (a transição inteira) e o carinho vem logo depois; sem "ouvindo" (ninguém digitou).
                if self.sleeping {
                    self.sleeping = false;
                    self.activity(Activity::Idle);
                    self.flush_queue();
                }
                self.last_seen = Instant::now();
                let now = self.now();
                // Carinho spammável: todo clique pode soltar corações, então a cena sempre se refaz.
                self.mascot.pet(now, sprite());
                self.refresh_scene();
                self.reschedule()
            }
            Msg::Wake => {
                self.wake();
                // O que esperava na fila vai agora.
                if !self.chat.busy {
                    self.flush_queue();
                }
                self.reschedule()
            }
            Msg::Retry => {
                self.problem = None;
                self.started = false;
                let (cfg, visible) = (self.cfg.clone(), self.visible);
                self.configure(cfg, visible)
            }
            Msg::Reopen => {
                self.wake();
                self.want = true;
                self.exited = false;
                self.activity(Activity::Idle);
                self.flush_queue();
                self.reschedule()
            }
            Msg::PlanToggle => {
                self.plan_open = !self.plan_open;
                Task::none()
            }
            Msg::TodosToggle => {
                self.todos_open = !self.todos_open;
                Task::none()
            }
            Msg::Saved => Task::none(),
            Msg::Scale(s) => {
                if (s - self.scale).abs() > f32::EPSILON && s > 0.0 {
                    self.scale = s;
                    self.pond.clear();
                    self.refresh_scene();
                }
                Task::none()
            }
        }
    }

    /// Telas do roteiro de capturas (`debug-shot`): os estados sintéticos da conversa.
    pub fn debug_steps(&self) -> usize {
        STEPS
    }

    /// Dados fixos para capturas comparáveis: sapo sem animação (movimento reduzido: poses paradas), lar
    /// e Claude "prontos" sem tocar no disco, sem problema na tela. Idempotente.
    #[cfg(feature = "fixture")]
    pub fn fixture(&mut self, _scenario: &str) {
        self.fixed = true;
        self.set_reduced(true);
        // O foco da caixa é o do passo (um evento de foco atrasado do passo anterior não vale).
        self.focused = self.debug_focus.unwrap_or(false);
        self.bar = 0.0;
        self.lar = Some(PathBuf::from(r"C:\Users\dev\.frog-devland\swamp"));
        self.app = Some(PathBuf::from(r"C:\Users\dev\AppData\Local\frog-devland\swamp"));
        self.mcp = true;
        self.claude = Some(PathBuf::from(r"C:\Users\dev\.local\bin\claude.exe"));
        self.problem = None;
        self.hold = None;
        self.refresh_scene();
        if self.debug_hearts {
            self.hearts = crate::mascot::Mascot::hearts_sample();
        }
    }

    /// Captura (`debug-shot`), tela `n`: cada uma monta um estado sintético da conversa, sem processo.
    pub fn debug_step(&mut self, n: usize) -> Task<Msg> {
        self.debug_focus = Some(n % STEPS == 1);
        #[cfg(feature = "fixture")]
        {
            self.debug_hearts = n.is_multiple_of(STEPS);
        }
        use serde_json::json;
        let ev = |v: serde_json::Value| proto::parse(&v.to_string());
        let say = |t: &str| ev(json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": t}}}));
        let tool = |id: &str, name: &str, input: serde_json::Value| ev(json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}));
        let done = |id: &str| ev(json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}}));
        let ask = |tool: &str, input: serde_json::Value| {
            ev(json!({"type": "control_request", "request_id": format!("r{n}"), "request": {"subtype": "can_use_tool", "tool_name": tool, "input": input, "permission_suggestions": [{"type": "addRules"}]}}))
        };
        self.chat = Chat::default();
        self.md.clear();
        self.sleeping = false;
        self.composer = text_editor::Content::new();
        self.focused = false;
        self.exited = false;
        self.chat.model = "claude-opus-5-5".into();
        let mut events = Vec::new();
        match n % STEPS {
            0 => {}
            1 => {
                self.chat.user("Arruma o aviso da status line pra mostrar o caminho antigo");
                // A lista do `/` flutuando sobre a caixa (o usuário digitando com o turno em andamento).
                self.commands = [("/compact", "Resume a conversa para liberar contexto"), ("/context", "Mostra o uso do contexto"), ("/cost", "Custo desta sessão"), ("/config", "Abre as configurações")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                self.composer = text_editor::Content::with_text("/co");
                self.slash_sel = 1;
                self.focused = true;
                events.extend([
                    tool("t1", "Grep", json!({"pattern": "statusLine"})),
                    done("t1"),
                    tool("t2", "Edit", json!({"file_path": r"C:\repo\settings.rs", "old_string": "a\nb\nc", "new_string": "a\nb\nc\nd\ne"})),
                    done("t2"),
                    tool("t3", "TodoWrite", json!({"todos": [
                        {"content": "Achar onde o statusLine é gravado", "status": "completed"},
                        {"content": "Mostrar o caminho antigo", "status": "completed"},
                        {"content": "Rodar os testes", "status": "in_progress"},
                        {"content": "Atualizar o SUMMARY.md", "status": "pending"}]})),
                    tool("t4", "Bash", json!({"command": "cargo test -p claude"})),
                ]);
            }
            2 => {
                self.chat.user("Gera um build novo pra eu testar");
                events.extend([say("[[neutro]]Vou compilar em release. Preciso da sua permissão para rodar o comando."), ask("Bash", json!({"command": "cargo build --release -p frog-devland"}))]);
            }
            3 => {
                self.chat.user("Sobe isso pra main");
                events.extend([
                    say("[[preocupado]]O push normal foi recusado: a main do GitHub tem commits que você não tem. Só um push forçado resolve, e ele **apaga** esses commits."),
                    ask("Bash", json!({"command": "git push --force origin main"})),
                ]);
            }
            4 => {
                self.chat.user("Cria um cor.txt com a minha cor favorita");
                events.extend([
                    say("Antes de criar, me conta uma coisa:"),
                    ask("AskUserQuestion", json!({"questions": [{"question": "Qual cor você prefere?", "header": "Cor", "multiSelect": false, "options": [
                        {"label": "Azul", "description": "Gravar azul em cor.txt"}, {"label": "Verde", "description": "Gravar verde em cor.txt"}]}]})),
                ]);
            }
            5 => {
                self.chat.user("Planeja antes: quero um cor.txt verde");
                self.chat.mode = "plan".into();
                events.extend([
                    say("[[orgulhoso]]Fiz o plano. Dá uma olhada:"),
                    ask("ExitPlanMode", json!({"plan": "# Criar cor.txt\n\nVocê escolheu **verde**.\n\n1. Criar `cor.txt` na pasta do lar.\n2. Gravar `verde`.\n\n## Como conferir\n\nLer o arquivo de volta."})),
                ]);
            }
            7 => {
                // Dormiu esperando você: o que foi cancelado e a mensagem na fila.
                self.chat.user("Escolhe uma cor e grava em cor.txt");
                events.extend([ask("AskUserQuestion", json!({"questions": [{"question": "Qual cor você prefere?", "options": [{"label": "Azul"}, {"label": "Verde"}]}]}))]);
                events.extend([
                    tool("t6", "Bash", json!({"command": "cargo build --release -p frog-devland"})),
                    ev(json!({"type": "control_request", "request_id": "r7b", "request": {"subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "t6", "input": {"command": "cargo build --release -p frog-devland"}, "permission_suggestions": []}})),
                ]);
            }
            _ => {
                self.chat.user("e aí, passou tudo?");
                self.chat.allowed(vec!["Bash(cargo clippy:*)".into()]);
                events.extend([
                    tool("t5", "Bash", json!({"command": "cargo clippy --workspace"})),
                    done("t5"),
                    say("[[cunt]]Passou **TUDO**. Zero aviso, 34 testes verdes. Esse PR tá impecável, diva."),
                    ev(json!({"type": "result", "subtype": "success", "is_error": false, "session_id": "", "total_cost_usd": 0.31, "result": ""})),
                ]);
            }
        }
        let t: Vec<Task<Msg>> = events.into_iter().map(|e| self.handle(e)).collect();
        if n % STEPS == 7 {
            self.chat.user("e depois abre ele");
            self.slept = Some((SleepWhy::Waiting, false));
            self.chat.expire_cards();
            self.fall_asleep();
            self.sync_users();
        }
        Task::batch(t)
    }

    fn menu_items(&self, menu: Menu) -> Vec<frog_devland_win::menu::Item> {
        use frog_devland_win::menu::Item;
        let check = |id: u32, label: &str, on: bool| Item::Check { id, label: label.to_string(), checked: on };
        let act = |id: u32, label: &str| Item::Action { id, label: label.to_string(), enabled: true };
        match menu {
            Menu::Mode => {
                let m = self.chat.mode.as_str();
                vec![
                    check(1, t!("Padrão: pede para editar e rodar", "Default: asks before editing and running"), m == "default" || m.is_empty()),
                    check(2, t!("Aceitar edições: edita sem perguntar", "Accept edits: edits without asking"), m == "acceptEdits"),
                    check(3, t!("Plano: só planeja, não mexe", "Plan: only plans, changes nothing"), m == "plan"),
                    check(4, t!("Auto: decide sozinho, com cuidado", "Auto: decides on its own, carefully"), m == "auto"),
                ]
            }
            Menu::Model => {
                if self.models.is_empty() {
                    return vec![Item::Action { id: 0, label: t!("Os modelos aparecem depois da 1ª mensagem", "Models show up after the first message").into(), enabled: false }];
                }
                self.models.iter().enumerate().map(|(i, (v, name))| check(i as u32 + 1, name, self.chat.model.contains(v.as_str()))).collect()
            }
            Menu::Mcp => {
                if self.mcp_servers.is_empty() {
                    return vec![Item::Action { id: 0, label: t!("Os servidores aparecem depois da 1ª mensagem", "Servers show up after the first message").into(), enabled: false }];
                }
                self.mcp_servers
                    .iter()
                    .map(|(name, st)| {
                        let st = match st.as_str() {
                            "connected" => t!("conectado", "connected"),
                            "failed" => t!("falhou", "failed"),
                            "pending" => t!("conectando", "connecting"),
                            "needs-auth" => t!("precisa entrar", "needs sign-in"),
                            "disabled" => t!("desligado", "off"),
                            o => o,
                        };
                        Item::Action { id: 0, label: format!("{name}: {st}"), enabled: false }
                    })
                    .collect()
            }
            Menu::More => {
                let mut v = vec![
                    act(1, t!("Nova conversa", "New conversation")),
                    act(2, t!("Guardar no diário agora", "Save to diary now")),
                    act(3, t!("Compactar (/compact)", "Compact (/compact)")),
                    Item::Separator,
                    act(4, t!("Abrir a pasta do lar", "Open home folder")),
                    act(6, t!("Abrir as permissões", "Open permissions")),
                    act(5, t!("Mandar dormir", "Put to sleep")),
                ];
                if let Some(ver) = &self.version {
                    v.push(Item::Separator);
                    v.push(Item::Action { id: 0, label: format!("Claude Code {ver}"), enabled: false });
                }
                if self.chat.cost_usd > 0.0 {
                    v.push(Item::Action { id: 0, label: fmt(t!("Esta conversa: US$ {}", "This conversation: US$ {}"), &[&decimal(self.chat.cost_usd, 2)]), enabled: false });
                }
                v
            }
        }
    }

    /// Sessão (só pedida), relógio e quadros do "segurar". Nada de I/O aqui: o exe já veio do `configure`.
    pub fn subscription(&self) -> Subscription<Msg> {
        let session = match (&self.lar, &self.app, self.want) {
            (Some(lar), Some(app), true) => match &self.claude {
                Some(claude) => {
                    let spec = Spec { brain: crate::session::Brain::default(), claude: claude.clone(), lar: lar.clone(), app: app.clone(), mcp: self.mcp, resume: self.resume.clone(), mode: if matches!(self.chat.mode.as_str(), "acceptEdits" | "plan" | "auto") { self.chat.mode.clone() } else { "default".into() } };
                    Subscription::run_with(Key { generation: self.generation, spec }, session_stream)
                }
                None => Subscription::run_with(self.generation, missing_claude),
            },
            _ => Subscription::none(),
        };
        Subscription::batch([session, Subscription::run_with(self.clock_epoch, clock_stream), if self.hold.is_some() { iced::window::frames().map(Msg::HoldFrame) } else { Subscription::none() }])
    }

    /// A ilha (`view.rs`).
    pub fn view(&self, l: &Look) -> Element<'_, Msg> {
        view::view(self, l)
    }
}

/// Uma sessão: só a geração a identifica (mudar a config no meio não sobe um 2º processo). Muda quando a
/// sessão acaba (`close_session`); o que chega de outra geração é ignorado.
#[derive(Debug, Clone)]
struct Key {
    generation: u64,
    spec: Spec,
}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.generation.hash(state);
    }
}

/// Eventos que a ilha não usa (não viram mensagem nem refazem as janelas).
fn useless(e: &Event) -> bool {
    matches!(e, Event::Other(_) | Event::Denied { .. } | Event::RateLimit { .. })
}

/// Junta deltas de texto seguidos (mesmo `parent`) e pensamentos repetidos: menos mensagens por segundo.
fn coalesce(batch: Vec<Out>) -> Vec<Out> {
    let mut out: Vec<Out> = Vec::with_capacity(batch.len());
    for o in batch {
        match (out.last_mut(), o) {
            (Some(Out::Event(Event::TextDelta { text, parent })), Out::Event(Event::TextDelta { text: more, parent: p2 })) if *parent == p2 => text.push_str(&more),
            (Some(Out::Event(Event::Thinking)), Out::Event(Event::Thinking)) => {}
            (_, o) => out.push(o),
        }
    }
    out
}

fn session_stream(k: &Key) -> impl iced::futures::Stream<Item = Msg> + use<> {
    use iced::futures::{SinkExt, StreamExt};
    let (generation, spec) = (k.generation, k.spec.clone());
    iced::stream::channel(64, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        // Conversa nova (dia novo ou "Nova conversa"): as dos dias anteriores saem (a memória fica no diário).
        if spec.resume.is_none() {
            prune_old_conversations(&spec.lar);
        }
        // O `.claude` do lar só pode ter permissões (nada de hook ou env plantado): confere antes de subir.
        if let Err(e) = home::sanitize_lar(&spec.lar) {
            let _ = out.send(Msg::Blocked(generation, e)).await;
            return;
        }
        match Session::start(&spec, move |o| {
            if !matches!(&o, Out::Event(e) if useless(e)) {
                let _ = tx.unbounded_send(o);
            }
        }) {
            Ok((s, in_job)) => {
                if !in_job {
                    eprintln!("[frog-devland] swamp: o claude ficou fora de um job (comandos longos podem sobrar)");
                }
                let link = Link(Arc::new(Mutex::new(s)));
                let _ = out.send(Msg::Connected(generation, link.clone())).await;
                while let Some(first) = rx.next().await {
                    // O que já chegou vai junto (sem timer): contrapressão natural.
                    let mut batch = vec![first];
                    while let Ok(more) = rx.try_recv() {
                        batch.push(more);
                    }
                    for o in coalesce(batch) {
                        if out.send(Msg::Session(generation, o)).await.is_err() {
                            return;
                        }
                    }
                }
            }
            Err(e) => {
                let _ = out.send(Msg::SpawnFailed(generation, e.to_string())).await;
            }
        }
    })
}

fn missing_claude(generation: &u64) -> impl iced::futures::Stream<Item = Msg> + use<> {
    let generation = *generation;
    iced::futures::stream::once(async move { Msg::SpawnFailed(generation, t!("não achei o claude.exe (PATH, %USERPROFILE%\\.local\\bin ou [dev] claude)", "couldn't find claude.exe (PATH, %USERPROFILE%\\.local\\bin or [dev] claude)").into()) })
}

/// O relógio do sapo: uma thread que dorme até o próximo prazo (ADR 0004). `None` = parado.
/// `epoch` muda quando a ilha sai: ao voltar, é outro relógio.
fn clock_stream(_epoch: &u64) -> impl iced::futures::Stream<Item = Msg> + use<> {
    use iced::futures::{SinkExt, StreamExt};
    iced::stream::channel(4, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, rx) = mpsc::channel::<Option<Instant>>();
        let (ticks, mut ticked) = iced::futures::channel::mpsc::unbounded::<()>();
        let ok = std::thread::Builder::new().name("devland-swamp-clock".into()).stack_size(64 * 1024).spawn(move || {
            let mut at: Option<Instant> = None;
            loop {
                let got = match at {
                    Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                    None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                };
                match got {
                    Ok(next) => at = next,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        at = None;
                        if ticks.unbounded_send(()).is_err() {
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });
        if ok.is_err() {
            return;
        }
        let _ = out.send(Msg::Clock(tx)).await;
        while ticked.next().await.is_some() {
            if out.send(Msg::Tick).await.is_err() {
                break;
            }
        }
    })
}

/// As conversas do Wooglet de dias anteriores saem dos transcripts do Claude Code (efêmeras: o que importa
/// ficou no diário). Faz I/O: só fora da UI.
fn prune_old_conversations(lar: &std::path::Path) {
    let Some(dir) = home::transcripts_dir(lar) else { return };
    let day = |t: std::time::SystemTime| {
        let secs = i64::try_from(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()).ok()?;
        frog_devland_win::system::local_time(secs).map(|l| (l.year, l.month, l.day))
    };
    home::prune_transcripts(&dir, lar, frog_devland_win::system::today(), day);
}

/// Tira as regras de `permissions.allow` do `.claude\settings.local.json` do lar (o Desfazer do "Sempre
/// permitir"). Arquivo que falta ou sem as regras: nada a fazer.
fn remove_rules(lar: &std::path::Path, rules: &[String]) -> Result<(), String> {
    let path = lar.join(r".claude\settings.local.json");
    let Ok(src) = std::fs::read_to_string(&path) else { return Ok(()) };
    // `.claude` desviado por link depois da instalação: não edita fora do lar.
    let base = std::fs::canonicalize(lar).map_err(|e| format!("{}: {e}", lar.display()))?;
    home::checked_dir(&lar.join(".claude"), &base)?;
    let mut v: serde_json::Value = serde_json::from_str(&src).map_err(|e| format!("{}: {e}", path.display()))?;
    let Some(allow) = v.pointer_mut("/permissions/allow").and_then(serde_json::Value::as_array_mut) else { return Ok(()) };
    allow.retain(|r| !r.as_str().is_some_and(|s| rules.iter().any(|x| x == s)));
    nilo::limpeza::write_if_changed(&path, &(serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n"))
}

/// O plano recolhido: cerca de 6 linhas com texto, cortado no fim de um bloco e nunca terminando num título
/// solto; "…" quando cortou.
fn plan_short(p: &str) -> String {
    let lines: Vec<&str> = p.lines().collect();
    let mut keep = 0;
    let mut filled = 0;
    for (i, l) in lines.iter().enumerate() {
        if !l.trim().is_empty() {
            filled += 1;
        }
        keep = i + 1;
        let block_end = lines.get(i + 1).is_none_or(|n| n.trim().is_empty());
        if (filled >= 6 && block_end) || filled >= 9 {
            break;
        }
    }
    let mut out: Vec<&str> = lines[..keep].to_vec();
    while out.last().is_some_and(|l| l.trim().is_empty() || l.trim_start().starts_with('#')) {
        out.pop();
    }
    let mut s = out.join("\n");
    if keep < lines.len() && lines[keep..].iter().any(|l| !l.trim().is_empty()) {
        s.push_str("\n\n…");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::plan_short;

    #[test]
    fn comandos_de_tela_respondem_na_ilha() {
        use super::{Msg, Swamp};
        let mut s = Swamp { composer: iced::widget::text_editor::Content::with_text("/status"), ..Swamp::default() };
        let _ = s.update(Msg::Send);
        assert!(matches!(s.chat.items.last(), Some(crate::chat::Item::Notice { title, .. }) if title == "Como estou"));
        s.composer = iced::widget::text_editor::Content::with_text("/agents");
        let _ = s.update(Msg::Send);
        assert!(s.pending.is_empty() && !s.want, "nada foi para o Claude");
        assert!(s.slash_matches().is_empty());
        s.composer = iced::widget::text_editor::Content::with_text("/m");
        let names: Vec<&str> = s.slash_matches().iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["/model", "/mcp", "/memory"]);
    }

    #[test]
    fn desfazer_tira_so_a_regra_do_arquivo() {
        let lar = std::env::temp_dir().join(format!("wooglet-undo-{}", std::process::id()));
        std::fs::create_dir_all(lar.join(".claude")).unwrap();
        let f = lar.join(r".claude\settings.local.json");
        std::fs::write(&f, r#"{"permissions":{"allow":["Bash(cargo build:*)","Read"],"deny":[]}}"#).unwrap();
        super::remove_rules(&lar, &["Bash(cargo build:*)".to_string()]).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["permissions"]["allow"], serde_json::json!(["Read"]));
        assert!(super::remove_rules(&lar.join("nada"), &["x".to_string()]).is_ok(), "sem arquivo: nada a fazer");
        let _ = std::fs::remove_dir_all(&lar);
    }

    #[test]
    fn aprovar_logo_que_o_cartao_aparece_e_ignorado() {
        use super::{Msg, Swamp};
        let mut s = Swamp::default();
        let ask = serde_json::json!({"type": "control_request", "request_id": "r1", "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": "cargo build"}}});
        let _ = s.update(Msg::Session(s.generation, crate::session::Out::Event(crate::proto::parse(&ask.to_string()))));
        let _ = s.update(Msg::Allow { id: "r1".into(), always: false });
        assert!(s.chat.pending().is_some(), "1 apertado junto com a chegada do cartão não aprova");
    }

    fn event(s: &mut super::Swamp, v: serde_json::Value) {
        let _ = s.update(super::Msg::Session(s.generation, crate::session::Out::Event(crate::proto::parse(&v.to_string()))));
    }

    fn delta(t: &str) -> serde_json::Value {
        serde_json::json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": t}}})
    }

    fn result() -> serde_json::Value {
        serde_json::json!({"type": "result", "subtype": "success", "is_error": false, "session_id": "", "total_cost_usd": 0.0, "result": ""})
    }

    #[test]
    fn fala_em_stream_e_refeita_por_linha_e_inteira_no_fim() {
        use super::{STREAM_STEP, Swamp, stream_wait};
        assert!(stream_wait(0, "oi"), "pouco texto sem linha nova espera");
        assert!(!stream_wait(0, "oi\n"), "linha nova refaz");
        assert!(!stream_wait(0, &"x".repeat(STREAM_STEP)), "passo cheio refaz");
        let long = "x".repeat(STREAM_STEP * 10);
        assert!(stream_wait(long.len(), &format!("{long}\nmais")), "fala longa: a linha nova sozinha não refaz");
        let mut s = Swamp::default();
        s.chat.user("oi");
        event(&mut s, delta("Olá"));
        event(&mut s, delta(" **mundo**"));
        let id = *s.md.keys().next().expect("a fala entrou");
        assert_eq!(s.sel_of(id).unwrap().content.text().trim_end(), "Olá", "o pedaço sem linha nova espera");
        event(&mut s, result());
        assert_eq!(s.sel_of(id).unwrap().content.text().trim_end(), "Olá mundo", "o fim do turno refaz com tudo");
    }

    #[test]
    fn fala_entre_comandos_aparece_inteira_sem_esperar_o_fim_do_turno() {
        use super::Swamp;
        let tool = |id: &str| serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Read", "input": {}}]}});
        let said = |t: &str| serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": t}]}});
        let shown = |s: &Swamp| -> Vec<String> {
            let ids = s.chat.items.iter().filter_map(|i| if let crate::chat::Item::Woo { id, .. } = i { Some(*id) } else { None });
            ids.map(|id| s.sel_of(id).expect("fala na tela").content.text().trim_end().to_string()).collect()
        };
        let mut s = Swamp::default();
        s.chat.user("lança");
        event(&mut s, delta("Os dois rascunhos bat"));
        event(&mut s, delta("em com o pedido."));
        assert_eq!(shown(&s), ["Os dois rascunhos bat"], "ainda escrevendo: o pedaço espera");
        event(&mut s, said("Os dois rascunhos batem com o pedido."));
        event(&mut s, tool("t1"));
        assert_eq!(shown(&s), ["Os dois rascunhos batem com o pedido."], "a fala acabou, o turno não");
        // A fala seguinte, em dia, não esconde uma anterior atrasada.
        s.md.values_mut().for_each(|m| (m.len, m.sel) = (2, crate::selectable::Sel::markdown("Os")));
        event(&mut s, delta("Pronto"));
        event(&mut s, delta("!"));
        assert_eq!(shown(&s), ["Os dois rascunhos batem com o pedido.", "Pronto"]);
        event(&mut s, result());
        assert_eq!(shown(&s), ["Os dois rascunhos batem com o pedido.", "Pronto!"]);
        // A sessão caiu no meio da fala: aparece até onde chegou.
        s.chat.user("e agora?");
        event(&mut s, delta("Vou "));
        event(&mut s, delta("olhar"));
        let _ = s.update(super::Msg::Session(s.generation, crate::session::Out::Exited(None)));
        assert_eq!(shown(&s).last().map(String::as_str), Some("Vou olhar"));
    }

    #[test]
    fn fala_do_usuario_so_vale_se_o_texto_ainda_bate() {
        use super::Swamp;
        use crate::chat::Item;
        let mut s = Swamp::default();
        s.chat.user("A");
        event(&mut s, delta("ok"));
        event(&mut s, result());
        let i = s.chat.items.iter().position(|it| matches!(it, Item::User { .. })).unwrap();
        assert!(s.user_sel(i, "A").is_some());
        // O índice passou a ser outra fala (ex.: recusa com texto + fila): a antiga nunca aparece no lugar dela.
        if let Some(Item::User { text, .. }) = s.chat.items.get_mut(i) {
            *text = "B".into();
        }
        assert!(s.user_sel(i, "B").is_none(), "falha fechado até sincronizar");
        s.sync_users();
        assert!(s.user_sel(i, "B").is_some_and(|sel| sel.same_source("B")));
    }

    #[test]
    fn fala_clicada_pede_o_teclado_e_solta_no_clique_fora() {
        use super::{Msg, SelKey, Swamp};
        use crate::chat::Item;
        let mut s = Swamp::default();
        s.chat.user("copia isso");
        event(&mut s, result());
        let i = s.chat.items.iter().position(|it| matches!(it, Item::User { .. })).unwrap();
        assert!(!s.keyboard_wanted());
        let _ = s.update(Msg::Select(SelKey::User(i), iced::widget::text_editor::Action::SelectAll));
        assert!(s.keyboard_wanted(), "o Ctrl+C precisa do teclado na ilha");
        let _ = s.keyboard_lost();
        assert!(!s.keyboard_wanted());
        // Edição não existe numa fala.
        let _ = s.update(Msg::Select(SelKey::User(i), iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Insert('x'))));
        assert_eq!(s.user_sel(i, "copia isso").unwrap().content.text().trim_end(), "copia isso");
    }

    #[test]
    fn avisos_de_problema_saem_quando_resolve() {
        use super::{BYPASS_PROBLEM, LAR_PROBLEM, Msg, Swamp};
        let mut s = Swamp::default();
        event(&mut s, serde_json::json!({"type": "system", "subtype": "status", "permissionMode": "bypassPermissions"}));
        assert!(matches!(&s.problem, Some((t, _)) if t == BYPASS_PROBLEM));
        event(&mut s, serde_json::json!({"type": "system", "subtype": "status", "permissionMode": "default"}));
        assert!(s.problem.is_none(), "trocou o modo: o aviso sai");
        s.want = true;
        let _ = s.update(Msg::Blocked(s.generation, "settings.json estranho".into()));
        assert!(matches!(&s.problem, Some((t, _)) if t == LAR_PROBLEM) && !s.want, "lar recusado: aviso e nada de processo");
        let _ = s.update(Msg::Retry);
        assert!(s.problem.is_none(), "Tentar de novo limpa e reinstala");
    }

    #[test]
    fn desfazer_so_confirma_o_que_gravou() {
        use super::{Msg, Swamp};
        use crate::chat::Item;
        let mut s = Swamp::default();
        s.chat.allowed(vec!["Bash(cargo build:*)".into()]);
        let i = s.chat.items.len() - 1;
        let generation = s.generation;
        let _ = s.update(Msg::Undone(vec!["Bash(cargo build:*)".into()], Ok(())));
        assert!(matches!(&s.chat.items[i], Item::Notice { title, undo, .. } if title == "Desfeito" && undo.is_empty()));
        assert_eq!(s.generation, generation + 1, "sem turno: a sessão recarrega já");
        // Com resposta em andamento: recarrega no fim dela, e o aviso diz isso.
        s.chat.user("roda");
        s.chat.allowed(vec!["Read".into()]);
        let j = s.chat.items.len() - 1;
        // Outro aviso entra depois: o Desfazer acha o seu pelas regras, não pela posição.
        s.chat.allowed(vec!["Bash(cargo test:*)".into()]);
        let _ = s.update(Msg::Undone(vec!["Read".into()], Ok(())));
        assert!(matches!(s.chat.items.last(), Some(Item::Notice { undo, .. }) if undo == &vec!["Bash(cargo test:*)".to_string()]), "o aviso novo continua com o seu Desfazer");
        assert!(s.reload_pending);
        assert!(matches!(&s.chat.items[j], Item::Notice { text, .. } if text.contains("quando esta resposta terminar")));
        // Falhou ao gravar: a regra continua, e o aviso é de erro.
        let _ = s.update(Msg::Undone(vec!["Bash(cargo test:*)".into()], Err("arquivo preso".into())));
        assert!(matches!(s.chat.items.last(), Some(Item::Notice { title, .. }) if title == "Não deu para desfazer"));
    }

    #[test]
    fn markdown_acompanha_a_poda_do_historico() {
        use super::{SHOWN, Swamp};
        let mut s = Swamp::default();
        for n in 0..260 {
            s.chat.user(&format!("pergunta {n}"));
            event(&mut s, serde_json::json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": format!("resposta {n}")}}}));
            event(&mut s, serde_json::json!({"type": "result", "subtype": "success", "is_error": false, "session_id": "", "total_cost_usd": 0.0, "result": ""}));
            // Logo depois da poda (a fala seguinte já sincronizou), o Markdown fica só com o que a tela mostra.
            if s.chat.pruned > 0 {
                break;
            }
        }
        assert!(s.chat.pruned > 0, "o histórico podou");
        let first = s.chat.first_woo_shown(SHOWN).unwrap();
        assert!(s.md.keys().all(|id| *id >= first), "o Markdown ficou só com o que a tela pode mostrar");
        assert!(s.md.len() <= SHOWN);
    }

    #[test]
    fn relogio_nao_recebe_o_mesmo_prazo_duas_vezes() {
        use super::{Msg, Swamp};
        let mut s = Swamp::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = s.update(Msg::Clock(tx));
        assert!(rx.try_recv().is_ok(), "o 1º prazo vai");
        let _ = s.reschedule();
        assert!(rx.try_recv().is_err(), "o mesmo prazo não acorda a thread de novo");
        let _ = s.update(Msg::Tick);
        assert!(rx.try_recv().is_ok(), "depois do disparo, o próximo prazo vai (mesmo se for igual)");
    }

    /// Escreve na caixa e aperta Enter.
    fn say(s: &mut super::Swamp, t: &str) {
        let _ = s.update(super::Msg::Fill(t.into()));
        let _ = s.update(super::Msg::Send);
    }

    fn ask() -> serde_json::Value {
        serde_json::json!({"type": "control_request", "request_id": "r1", "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": "cargo build"}, "permission_suggestions": []}})
    }

    #[test]
    fn dormir_com_cartao_esperando_libera_a_conversa() {
        use super::{Msg, SleepWhy, Swamp};
        use crate::chat::Item;
        let mut s = Swamp::default();
        s.chat.user("compila");
        event(&mut s, ask());
        s.chat.user("e testa");
        s.revert_mode = true;
        s.chat.mode = "acceptEdits".into();
        let old = s.generation;
        s.slept = Some((SleepWhy::Waiting, false));
        s.fall_asleep();
        assert!(s.sleeping && !s.chat.busy && s.chat.pending().is_none(), "sem processo não há turno nem cartão");
        assert_eq!(s.chat.mode, "default", "as edições automáticas do plano não passam para a próxima sessão");
        assert!(matches!(s.chat.items.last(), Some(Item::User { queued: true, .. })), "a fila fica");
        say(&mut s, "voltei");
        assert!(!s.sleeping && s.want && s.chat.busy);
        assert_eq!(s.pending, [crate::proto::user("e testa\n\nvoltei")], "a fila vai junto, na frente");
        assert!(s.chat.items.iter().all(|i| !matches!(i, Item::User { queued: true, .. })));
        // O fim atrasado do processo antigo não derruba o novo.
        let _ = s.update(Msg::Session(old, crate::session::Out::Exited(None)));
        assert!(s.want && s.chat.busy && !s.exited);
        event(&mut s, result());
        assert!(!s.chat.busy && !s.sleeping);
    }

    #[test]
    fn voltar_durante_o_diario_cancela_o_sono() {
        use super::{SleepWhy, Swamp};
        use std::time::Instant;
        let mut s = Swamp::default();
        s.chat.hidden_turn();
        s.going_to_sleep = true;
        s.diary_since = Some(Instant::now());
        s.slept = Some((SleepWhy::Idle, false));
        say(&mut s, "voltei");
        assert!(!s.going_to_sleep && s.slept.is_none());
        assert!(s.diary_since.is_some(), "o diário segue com prazo: travado, não prende a mensagem");
        event(&mut s, result());
        assert!(!s.sleeping && s.chat.busy, "o diário acabou: a mensagem da fila abre o turno dela");
        assert_eq!(s.pending, [crate::proto::user("voltei")]);
        event(&mut s, result());
        assert!(!s.sleeping && !s.chat.busy, "a resposta chegou inteira e ele segue acordado");
    }

    #[test]
    fn diario_sem_ninguem_termina_dormindo() {
        use super::{SleepWhy, Swamp};
        let mut s = Swamp::default();
        s.chat.hidden_turn();
        s.going_to_sleep = true;
        s.slept = Some((SleepWhy::Idle, false));
        event(&mut s, result());
        assert!(s.sleeping && !s.chat.busy);
        assert_eq!(s.slept, Some((SleepWhy::Idle, true)));
    }

    #[test]
    fn nova_conversa_no_meio_do_diario_comeca_limpa() {
        use super::{Menu, Msg, Swamp};
        let mut s = Swamp::default();
        s.chat.hidden_turn();
        s.going_to_sleep = true;
        s.diary_since = Some(std::time::Instant::now());
        s.pending.push("velha".into());
        let _ = s.update(Msg::Picked(Menu::More, Some(1)));
        assert!(!s.going_to_sleep && s.diary_since.is_none() && s.pending.is_empty() && !s.chat.busy);
        say(&mut s, "oi");
        assert_eq!(s.pending, [crate::proto::user("oi")]);
    }

    #[test]
    fn tentar_de_novo_manda_o_que_nao_saiu() {
        use super::{Msg, Ready, Swamp};
        let mut s = Swamp::default();
        say(&mut s, "oi");
        let _ = s.update(Msg::SpawnFailed(s.generation, "não achei".into()));
        assert!(!s.want);
        let ready = Ready { lar: "l".into(), app: "a".into(), mcp: false, claude: Some("c".into()), resume: None };
        let _ = s.update(Msg::Lar(Ok(ready)));
        assert!(s.want && s.pending.len() == 1, "a mensagem que esperava sobe a sessão");
    }

    /// Uma sessão de mentira: um processo que não faz nada, só para haver `link`.
    fn linked(s: &mut super::Swamp) {
        use crate::session::{Brain, Session, Spec};
        use std::sync::{Arc, Mutex};
        let exe = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap()).join(r"System32\where.exe");
        let dir = std::env::temp_dir();
        let spec = Spec { brain: Brain::Claude, claude: exe, lar: dir.clone(), app: dir, mcp: false, resume: None, mode: "default".into() };
        let (ses, _) = Session::start(&spec, |_| {}).unwrap();
        let _ = s.update(super::Msg::Connected(s.generation, super::Link(Arc::new(Mutex::new(ses)))));
    }

    /// Os prazos são curtos nos testes: no Windows, o `Instant` não volta para antes de o PC ligar.
    fn ago(d: std::time::Duration) -> std::time::Instant {
        std::time::Instant::now().checked_sub(d + std::time::Duration::from_secs(1)).unwrap()
    }

    #[test]
    fn cartao_que_chega_tarde_tem_o_prazo_inteiro() {
        use super::{Msg, SLEEP_AFTER, SleepWhy, Swamp};
        let mut s = Swamp::default();
        s.chat.user("compila tudo");
        linked(&mut s);
        s.last_seen = ago(SLEEP_AFTER);
        event(&mut s, ask());
        let _ = s.update(Msg::Tick);
        assert!(!s.sleeping && s.chat.pending().is_some(), "o turno demorou, mas o cartão acabou de aparecer");
        s.card_since = Some(ago(SLEEP_AFTER));
        let _ = s.update(Msg::Tick);
        assert!(s.sleeping);
        assert_eq!(s.slept, Some((SleepWhy::Waiting, false)));
    }

    #[test]
    fn acordar_manda_a_fila() {
        use super::{Msg, Swamp};
        for wake in [Msg::Wake, Msg::Pet, Msg::Reopen] {
            let mut s = Swamp::default();
            s.chat.user("compila");
            s.chat.user("e testa");
            s.fall_asleep();
            s.sleeping = !matches!(wake, Msg::Reopen);
            let _ = s.update(wake);
            assert!(!s.sleeping && s.want && s.chat.busy);
            assert_eq!(s.pending, [crate::proto::user("e testa")]);
            assert!(s.chat.items.iter().all(|i| !matches!(i, crate::chat::Item::User { queued: true, .. })));
        }
        // Mexer na caixa não esconde o botão enquanto há fila; mandar uma mensagem acorda e leva tudo.
        let mut s = Swamp::default();
        s.chat.user("compila");
        s.chat.user("e testa");
        s.fall_asleep();
        let _ = s.update(Msg::Focus);
        let _ = s.update(Msg::Fill("e abre".into()));
        assert!(s.sleeping && !s.want);
        let _ = s.update(Msg::Send);
        assert!(!s.sleeping);
        assert_eq!(s.pending, [crate::proto::user("e testa\n\ne abre")]);
        // Fila vazia: acordar não sobe processo.
        let mut s = Swamp::default();
        s.fall_asleep();
        let _ = s.update(Msg::Wake);
        assert!(!s.want && !s.chat.busy);
    }

    #[test]
    fn texto_no_lugar_do_cartao_sai_uma_vez_so() {
        use super::Swamp;
        let mut s = Swamp::default();
        s.chat.user("compila");
        event(&mut s, ask());
        s.card_since = None;
        say(&mut s, "usa o make");
        assert_eq!(s.pending.len(), 1, "a recusa leva o texto");
        assert!(s.pending[0].contains("usa o make") && s.pending[0].contains("control_response"));
        s.pending.clear();
        event(&mut s, result());
        assert!(s.pending.is_empty() && !s.chat.busy, "não vai de novo no fim do turno");
    }

    #[test]
    fn comando_no_meio_do_turno_vai_uma_vez_e_sozinho() {
        use super::{Menu, Msg, Swamp};
        let mut s = Swamp::default();
        s.chat.user("compila");
        say(&mut s, "e testa");
        let _ = s.update(Msg::Picked(Menu::More, Some(3)));
        let _ = s.update(Msg::Picked(Menu::More, Some(2)));
        assert!(s.pending.is_empty(), "nada fura o turno em andamento");
        for want in ["/diario", "e testa", "/compact"] {
            event(&mut s, result());
            assert_eq!(std::mem::take(&mut s.pending), [crate::proto::user(want)]);
        }
        event(&mut s, result());
        assert!(s.pending.is_empty() && !s.chat.busy);
    }

    #[test]
    fn fala_sem_resposta_nenhuma_volta_para_a_fila_na_queda() {
        use super::{Msg, Swamp};
        let exited = || crate::session::Out::Exited(None);
        let mut s = Swamp { resume: Some("11111111-2222-4333-8444-555555555555".into()), ..Swamp::default() };
        let today = s.resume.clone();
        say(&mut s, "oi");
        linked(&mut s);
        assert!(s.pending.is_empty(), "foi ao processo");
        let _ = s.update(Msg::Session(s.generation, exited()));
        assert!(s.exited && !s.chat.busy);
        let _ = s.update(Msg::Reopen);
        assert_eq!(s.pending, [crate::proto::user("oi")]);
        assert_eq!(s.resume, today, "Reabrir continua a conversa de hoje");
        // Com resposta começada, não vai de novo.
        event(&mut s, delta("oi!"));
        let _ = s.update(Msg::Session(s.generation, exited()));
        assert!(s.chat.take_queued().is_empty());
    }

    #[test]
    fn a_fila_que_volta_e_a_fala_certa() {
        use super::Swamp;
        use crate::chat::Item;
        let mut s = Swamp::default();
        say(&mut s, "B");
        s.chat.user_sent("D");
        s.close_session();
        let queued: Vec<&str> = s.chat.items.iter().filter_map(|i| if let Item::User { text, queued: true } = i { Some(text.as_str()) } else { None }).collect();
        assert_eq!(queued, ["B"]);
    }

    #[test]
    fn conversa_que_nao_existe_mais_comeca_outra() {
        use super::Swamp;
        let mut s = Swamp { resume: Some("11111111-2222-4333-8444-555555555555".into()), ..Swamp::default() };
        say(&mut s, "oi");
        linked(&mut s);
        event(&mut s, serde_json::json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "session_id": "11111111-2222-4333-8444-555555555555", "errors": ["No conversation found with session ID: 11111111-2222-4333-8444-555555555555"], "startup_failure_reason": "resume_target_not_found"}));
        assert!(s.resume.is_none() && s.chat.session_id.is_empty() && s.fresh);
        assert!(s.want && s.chat.busy && s.link.is_none());
        assert_eq!(s.pending, [crate::proto::user("oi")], "a mensagem segue na conversa nova");
    }

    #[test]
    fn modo_escolhido_com_a_sessao_subindo_vale_o_ultimo() {
        use super::{Menu, Msg, Swamp};
        let mut s = Swamp::default();
        say(&mut s, "oi");
        let _ = s.update(Msg::Picked(Menu::Mode, Some(4)));
        assert!(s.mode_changed);
        assert_eq!(s.pending, [crate::proto::user("oi")], "o modo não fica na fila de linhas");
        let _ = s.update(Msg::Picked(Menu::Mode, Some(1)));
        assert_eq!(s.chat.mode, "default");
        linked(&mut s);
        assert!(!s.mode_changed);
    }

    #[test]
    fn queda_e_sono_nao_aparecem_juntos() {
        use super::{Msg, Swamp};
        let mut s = Swamp::default();
        s.chat.user("oi");
        let _ = s.update(Msg::Session(s.generation, crate::session::Out::Exited(None)));
        assert!(s.exited);
        s.fall_asleep();
        assert!(s.sleeping && !s.exited);
        let _ = s.update(Msg::Reopen);
        assert!(!s.sleeping, "Reabrir também acorda");
    }

    #[test]
    fn limpar_com_cartao_na_tela_comeca_outra_conversa() {
        use super::Swamp;
        let mut s = Swamp::default();
        s.chat.user("compila");
        event(&mut s, ask());
        s.card_since = None;
        say(&mut s, "/clear");
        assert!(s.chat.items.is_empty() && s.pending.is_empty());
    }

    #[test]
    fn diario_travado_nao_prende_quem_voltou() {
        use super::{DIARY_MAX, Msg, SLEEP_AFTER, Swamp};
        let mut s = Swamp::default();
        linked(&mut s);
        s.turns = 3;
        s.last_seen = ago(SLEEP_AFTER);
        let _ = s.update(Msg::Tick);
        assert!(s.going_to_sleep && s.chat.busy, "foi guardar o diário");
        say(&mut s, "voltei");
        assert!(s.pending.is_empty(), "espera o diário");
        s.diary_since = Some(ago(DIARY_MAX));
        let _ = s.update(Msg::Tick);
        assert!(!s.sleeping && s.link.is_none() && s.want, "o diário travou: sessão nova");
        assert_eq!(s.pending, [crate::proto::user("voltei")]);
    }

    #[test]
    fn o_que_nao_saiu_volta_para_a_fila_ao_dormir() {
        use super::{Menu, Msg, Ready, Swamp};
        let mut s = Swamp::default();
        say(&mut s, "oi");
        let _ = s.update(Msg::SpawnFailed(s.generation, "não achei".into()));
        let _ = s.update(Msg::Picked(Menu::More, Some(5)));
        let ready = Ready { lar: "l".into(), app: "a".into(), mcp: false, claude: Some("c".into()), resume: None };
        let _ = s.update(Msg::Lar(Ok(ready)));
        assert!(s.sleeping && !s.want && s.pending.is_empty(), "dormindo, nada sobe sozinho");
        // Trocar o modo com ele dormindo só anota.
        let _ = s.update(Msg::Picked(Menu::Mode, Some(3)));
        assert!(!s.want && s.chat.mode == "plan");
        say(&mut s, "voltei");
        assert_eq!(s.pending, [crate::proto::user("oi\n\nvoltei")], "um turno só, na ordem");
    }

    #[test]
    fn mensagem_antes_do_lar_continua_a_conversa_de_hoje() {
        use super::{Msg, Ready, Swamp};
        let id = "0123abcd-0000-4000-8000-000000000000";
        let ready = || Ready { lar: "l".into(), app: "a".into(), mcp: false, claude: Some("c".into()), resume: Some(id.into()) };
        let mut s = Swamp::default();
        say(&mut s, "oi");
        let _ = s.update(Msg::Lar(Err("sem pasta".into())));
        let _ = s.update(Msg::Lar(Ok(ready())));
        assert_eq!((s.want, s.resume.as_deref()), (true, Some(id)));
        // Já subindo: o que veio do disco não troca a conversa.
        s.resume = None;
        let _ = s.update(Msg::Lar(Ok(ready())));
        assert!(s.resume.is_none());
    }

    #[test]
    fn conversa_do_dia_esquecida_nao_volta() {
        use super::{day_id, day_text};
        let id = "0123abcd-0000-4000-8000-000000000000";
        assert_eq!(day_id(&day_text(id, "2026-12-29"), "2026-12-29").as_deref(), Some(id));
        assert_eq!(day_id(&day_text(id, "2026-12-28"), "2026-12-29"), None, "a de ontem");
        assert_eq!(day_id(&day_text("", "2026-12-29"), "2026-12-29"), None, "Nova conversa");
        assert_eq!(day_id("lixo", "2026-12-29"), None);
    }

    #[test]
    fn a_fila_so_vai_com_alguem_olhando() {
        use super::{Menu, Msg, Swamp};
        let mut s = Swamp::default();
        s.chat.enqueue("depois");
        s.sleeping = true;
        // Comando da ilha: ele segue dormindo, com o "Acordar" na tela.
        say(&mut s, "/status");
        assert!(s.sleeping && s.chat.has_queued() && !s.want);
        let _ = s.update(Msg::Wake);
        assert!(!s.sleeping && !s.chat.has_queued());
        // O diário antes de dormir acabou: a fila espera.
        let mut s = Swamp::default();
        s.chat.hidden_turn();
        s.chat.enqueue("depois");
        s.going_to_sleep = true;
        event(&mut s, result());
        assert!(s.sleeping && s.chat.has_queued() && !s.want && s.pending.is_empty());
        // Modo escolhido durante o turno do plano aprovado: fica.
        let mut s = Swamp::default();
        s.chat.user("vai");
        s.revert_mode = true;
        let _ = s.update(Msg::Picked(Menu::Mode, Some(3)));
        event(&mut s, result());
        assert_eq!(s.chat.mode, "plan");
    }

    #[test]
    fn processo_que_cai_continua_a_conversa_e_nova_nao_volta_a_antiga() {
        use super::{Menu, Msg, Ready, Swamp};
        let id = "0123abcd-0000-4000-8000-000000000000";
        let mut s = Swamp::default();
        s.chat.user("oi");
        s.want = true;
        s.chat.session_id = id.into();
        let g = s.generation;
        let _ = s.update(Msg::Session(g, crate::session::Out::Exited(None)));
        assert!(s.exited && !s.chat.busy && s.generation > g);
        assert_eq!(s.resume.as_deref(), Some(id));
        // Erro atrasado de uma sessão que já acabou não derruba a de agora.
        say(&mut s, "e aí?");
        let _ = s.update(Msg::SpawnFailed(g, "velho".into()));
        assert!(s.want && s.problem.is_none());
        let _ = s.update(Msg::Picked(Menu::More, Some(1)));
        let ready = Ready { lar: "l".into(), app: "a".into(), mcp: false, claude: None, resume: Some(id.into()) };
        let _ = s.update(Msg::Lar(Ok(ready)));
        assert!(s.resume.is_none(), "a conversa que você deixou não volta");
    }

    #[test]
    fn aviso_de_dormir_diz_o_motivo_de_verdade() {
        use super::{Menu, Msg, SleepWhy, Swamp};
        let mut s = Swamp::default();
        let _ = s.update(Msg::Picked(Menu::More, Some(5)));
        assert!(s.sleeping);
        assert_eq!(s.slept, Some((SleepWhy::Asked, false)), "mandou dormir sem conversa: nada de \"guardou no diário\"");
    }

    #[test]
    fn plano_recolhido_nao_termina_em_titulo() {
        let p = "# Criar cor.txt\n\nVocê escolheu **verde**.\n\n1. Criar\n2. Gravar\n3. Ler\n\n## Como conferir\n\nLer o arquivo.\n\n## Riscos\n\nNenhum.";
        let s = plan_short(p);
        assert!(!s.trim_end_matches(['…', '\n']).trim_end().ends_with("Como conferir"), "{s}");
        assert!(s.ends_with('…'));
        assert_eq!(plan_short("# A\n\nb"), "# A\n\nb");
    }
}
