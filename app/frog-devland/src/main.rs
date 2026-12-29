//! Frog Devland: ilhas flutuantes no desktop (iced daemon), no visual do Windows 11, com hot-reload.
//! Uso: `frog-devland [--instance <nome>] [--config <dir>]`. Config: `%APPDATA%\<app>\{config,theme}.toml`
//! (criados no 1º uso; `<app>` = `frog-devland` ou `frog-devland-<nome>`). Log: `%LOCALAPPDATA%\<app>\frog-devland.log`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod applog;
mod debug;
mod layout;
mod mcp;
mod surfaces;
mod update;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use frog_devland_config::{Island, Loaded, MonitorSel};
use frog_devland_ui::{self as ui, Look, SystemColors};
use iced::futures::executor::ThreadPool;
use iced::futures::{SinkExt, StreamExt};
use iced::window;
use frog_devland_i18n::m;
use iced::{Color, Element, Subscription, Task, theme};

/// Roda `f` numa thread curta `devland-io` (gravações da config) e entrega o resultado como mensagem.
fn io<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) -> Msg + Send + 'static) -> Task<Msg> {
    on_thread("devland-io", f, done)
}

/// Como [`io`], numa thread com outro nome.
fn on_thread<T: Send + 'static>(name: &'static str, f: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) -> Msg + Send + 'static) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name(name.into()).stack_size(256 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        rx.await.ok().map(done)
    })
    .and_then(Task::done)
}

/// Executor de 1 thread (o `thread-pool` padrão cria 1 por CPU lógica).
struct OneThread(ThreadPool);

impl iced::Executor for OneThread {
    fn new() -> Result<Self, iced::futures::io::Error> {
        ThreadPool::builder().pool_size(1).name_prefix("devland-exec").create().map(Self)
    }
    fn spawn(&self, f: impl Future<Output = ()> + Send + 'static) {
        self.0.spawn_ok(f);
    }
    fn block_on<T>(&self, f: impl Future<Output = T>) -> T {
        iced::futures::executor::block_on(f)
    }
}

#[derive(Debug, Clone)]
enum Msg {
    Opened(window::Id),
    Styled(window::Id, Result<(isize, Option<String>), String>),
    Layered(Result<(), String>),
    Reloaded(Box<Result<Loaded, Vec<String>>>),
    Closed(window::Id),
    /// Monitores ou tema do Windows mudaram.
    Display(frog_devland_win::display::Event),
    /// Win+D ou cobertura das ilhas mudou.
    Win(frog_devland_win::winevents::Event),
    Nilo(nilo::Msg),
    /// Atualização do app: um passo terminou.
    Update(update::Event),
    /// Task Land.
    Tasks(tasks::Msg),
    /// Claude Land.
    Claude(claude::Msg),
    /// Swamp Land.
    Swamp(swamp::Msg),
    /// Janela de configuração (assistente).
    Setup(setup::Msg),
    /// Enter (`true`) ou Esc numa janela (só vale na de configuração).
    SetupKey(window::Id, bool),
    /// Escala (DPI) de uma janela mudou.
    Rescaled(window::Id, f32),
    /// Pedido do servidor MCP à UI.
    Mcp(mcp::Pending),
    /// Servidor MCP subiu (porta) ou falhou.
    McpStatus(Result<u16, String>),
    /// Uma janela nossa perdeu o foco (só ouvido com o teclado ligado).
    Unfocused(window::Id),
    /// Depuração (feature `debug-shot`): capturar as ilhas no passo `n` do roteiro e seguir para o próximo.
    DebugShot(usize),
    /// Depuração: levar cada módulo à tela `n` do roteiro (a captura vem depois).
    DebugTab(usize),
    /// Depuração: dados fixos de novo e mais uma espera antes da foto do passo `n`.
    DebugSettle(usize),
    /// Depuração com dados fixos: roteiro acabou, o app sai.
    DebugDone,
    /// Uma janela mudou de tamanho (repassado ao módulo).
    Resized(window::Id, iced::Size),
    /// Áreas novas (borda solta ou Salvar no modo layout).
    Areas(layout::Areas),
    /// Resultado de gravar áreas (borda, modo layout, Opções).
    AreaSaved(Result<(), String>),
}

/// Janela viva de uma ilha (uma por monitor com `monitor = "all"`).
struct Live {
    island: Island,
    /// Monitor (`None` = principal).
    device: Option<String>,
    styled: bool,
    /// HWND após o estilo (0 antes): vigiado para "coberta".
    hwnd: isize,
}

impl Live {
    fn key(&self) -> (String, Option<String>) {
        (self.island.id.clone(), self.device.clone())
    }
}

struct App {
    dir: PathBuf,
    loaded: Loaded,
    sys: Option<SystemColors>,
    look: Look,
    /// Tema do iced do `look` (recalculado só quando o look muda; o iced pede a cada update).
    iced_theme: iced::Theme,
    live: BTreeMap<window::Id, Live>,
    nilo: nilo::Nilo,
    tasks: tasks::Tasks,
    claude: claude::Claude,
    swamp: swamp::Swamp,
    desktop_shown: bool,
    /// Todas as ilhas cobertas por outras janelas.
    covered: bool,
    /// Tela acesa e sessão desbloqueada.
    screen: bool,
    /// Trazida para a frente pelo atalho (desde): sai quando o foco muda.
    front: Option<std::time::Instant>,
    /// Módulo com o teclado ligado agora (campo de texto aberto).
    kbd: Option<&'static str>,
    /// Estado do servidor MCP (`None` = desligado/subindo).
    mcp: Option<Result<u16, String>>,
    /// O roteiro de capturas (`debug-shot`) já começou (a 1ª janela aberta dispara; as outras, não).
    shots_started: bool,
    /// Atualização do app.
    updater: update::Updater,
    /// O aplicador espera esta partida dar certo (`--updated <nome>`): avisado na 1ª janela aberta.
    applier: Option<String>,
    /// Janela de configuração aberta (assistente da 1ª execução ou "Revisar configuração").
    setup: Option<(window::Id, setup::Setup)>,
}

impl App {
    /// Ilhas desejadas `(ilha, monitor)`: `all` vira uma por monitor conectado; `secondary` vai ao
    /// 1º monitor não principal (ou ao principal, se só houver um).
    fn wanted(&self) -> Vec<(Island, Option<String>)> {
        // Enumera monitores só se alguma ilha não é `primary`.
        let any_other = self.loaded.config.islands.iter().any(|s| s.visible && s.monitor != MonitorSel::Primary);
        let monitors = if any_other { frog_devland_win::monitors::all() } else { Vec::new() };
        let mut out = Vec::new();
        for s in self.loaded.config.islands.iter().filter(|s| s.visible) {
            match s.monitor {
                MonitorSel::Primary => out.push((s.clone(), None)),
                MonitorSel::Secondary => out.push((s.clone(), monitors.iter().find(|m| !m.primary).map(|m| m.device.clone()))),
                MonitorSel::All => out.extend(monitors.iter().map(|m| (s.clone(), (!m.primary).then(|| m.device.clone())))),
            }
        }
        out
    }

    /// Abre a janela de configuração (ou traz a já aberta para a frente).
    fn open_setup(&mut self, mode: setup::Mode) -> Task<Msg> {
        if let Some((id, _)) = &self.setup {
            return window::gain_focus(*id);
        }
        let (s, detect) = setup::Setup::new(mode, &self.loaded.config, self.dir.clone());
        let (id, open) = window::open(window::Settings {
            size: iced::Size::new(720.0, 640.0),
            min_size: Some(iced::Size::new(560.0, 480.0)),
            position: window::Position::Centered,
            exit_on_close_request: true,
            ..Default::default()
        });
        self.setup = Some((id, s));
        // Janela normal (não ilha): o ícone do exe vai junto, como em qualquer app do Windows.
        let icon = open.then(surfaces::icon_task).discard();
        // Capturas: nada da máquina é lido (a mensagem, mesmo ignorada, refaria o layout na hora da foto).
        if debug::fixture().is_some() { icon } else { Task::batch([icon, detect.map(Msg::Setup)]) }
    }

    /// Telas do roteiro de capturas de um módulo.
    fn module_steps(&self, module: &str) -> usize {
        match module {
            "nilo" => self.nilo.debug_steps(),
            "tasks" => self.tasks.debug_steps(),
            "claude" => self.claude.debug_steps(),
            "swamp" => self.swamp.debug_steps(),
            _ => 1,
        }
    }

    /// Passos do roteiro de capturas: o do módulo com mais telas (os outros param na última).
    fn debug_steps(&self) -> usize {
        [self.nilo.debug_steps(), self.tasks.debug_steps(), self.claude.debug_steps(), self.swamp.debug_steps()].into_iter().max().unwrap_or(1)
    }

    /// Dados fixos em todos os módulos (`DEVLAND_FIXTURE`, só com `debug-shot`).
    #[cfg(feature = "debug-shot")]
    fn fixture(&mut self) {
        if let Some(s) = debug::fixture() {
            // Cenários de idioma: os dados são os do `base`, o texto muda.
            match s {
                "en" => frog_devland_i18n::set(frog_devland_i18n::Lang::En),
                "pseudo" => frog_devland_i18n::set(frog_devland_i18n::Lang::Pseudo),
                _ => {}
            }
            self.nilo.fixture(s);
            self.tasks.fixture(s);
            self.claude.fixture(s);
            self.swamp.fixture(s);
        }
    }

    /// Ver acima (feature desligada: nada).
    #[cfg(not(feature = "debug-shot"))]
    fn fixture(&mut self) {}

    /// Config da ilha dos agentes: a distro é a efetiva da Dev (a padrão do WSL quando a config deixa vazio).
    /// A ilha só lê algo estando na config (a 1ª leitura dos transcripts é cara); dados fixos: nada.
    fn configure_agents(&mut self) -> Task<Msg> {
        if !self.has_agent_land() || debug::fixture().is_some() {
            return Task::none();
        }
        let n = &self.loaded.config.nilo;
        // As conversas do Wooglet (no lar dele) são efêmeras: não poluem as Sessões.
        let lar = swamp::home::effective_dir(&self.loaded.config.swamp.home);
        let skip = lar.as_deref().and_then(swamp::home::transcripts_dir).into_iter().collect();
        let cc = claude::Cfg { claude: n.claude.clone(), codex: self.loaded.config.agents.codex.clone(), distro: self.nilo.distro().to_owned(), profile: n.terminal_profile.clone(), notify: n.notify, hide: lar.into_iter().collect(), skip, follow: follows_app() };
        let visible = !self.paused();
        self.claude.configure(cc, visible).map(Msg::Claude)
    }

    /// Fecha as que saíram, reestiliza as mantidas que mudaram (ou todas, com `force`), abre as novas.
    fn reconcile(&mut self, force: bool) -> Task<Msg> {
        let configured = self.nilo.configure(&self.loaded.config.nilo, self.options_ctx()).map(Msg::Nilo);
        let tasks_cfg = self.tasks.configure(&self.dir).map(Msg::Tasks);
        let claude_cfg = self.configure_agents();
        let n = &self.loaded.config.nilo;
        let mut wanted: BTreeMap<(String, Option<String>), Island> =
            self.wanted().into_iter().map(|(s, d)| ((s.id.clone(), d), s)).collect();
        // Swamp Land: a Limpeza passa a pedir ao Wooglet; o lar só é montado com a ilha na config.
        let has_swamp = self.loaded.config.islands.iter().any(|s| s.visible && s.module == "swamp");
        self.nilo.wooglet = has_swamp;
        let mcp = &self.loaded.config.mcp;
        let sc = swamp::Cfg {
            claude: n.claude.clone(),
            mcp_port: mcp.enabled.then_some(mcp.port),
            mcp_token: if mcp.enabled { mcp.token.clone() } else { String::new() },
            home: self.loaded.config.swamp.home.clone(),
        };
        let swamp_cfg = if has_swamp && debug::fixture().is_some() {
            // Dados fixos (capturas): nada de instalar o lar nem procurar o Claude.
            Task::none()
        } else if has_swamp {
            let visible = !self.paused();
            self.swamp.configure(sc, visible).map(Msg::Swamp)
        } else {
            Task::none()
        };
        let mut tasks = vec![configured, tasks_cfg, claude_cfg, swamp_cfg];
        let ids: Vec<window::Id> = self.live.keys().copied().collect();
        for wid in ids {
            let key = self.live[&wid].key();
            match wanted.remove(&key) {
                Some(s) => {
                    let changed = self.live.get(&wid).is_some_and(|l| l.island != s);
                    if let Some(l) = self.live.get_mut(&wid) {
                        l.island = s;
                    }
                    if changed || force {
                        tasks.push(self.restyle(wid));
                    }
                }
                None => {
                    self.live.remove(&wid);
                    tasks.push(window::close(wid));
                }
            }
        }
        for ((_, device), island) in wanted {
            let (id, open) = window::open(surfaces::window_settings());
            self.live.insert(id, Live { island, device, styled: false, hwnd: 0 });
            tasks.push(open.map(Msg::Opened));
        }
        self.nilo.set_copies(self.live.values().filter(|l| l.island.module == "nilo").count());
        tasks.push(self.drop_orphan_keyboard());
        self.sync_swamp();
        Task::batch(tasks)
    }

    /// Sem janela da Swamp Land (fora da config, fechada ou sem monitor), ninguém lê a sessão nem o relógio
    /// dela: nada do Wooglet fica vivo.
    fn sync_swamp(&mut self) {
        if !self.live.values().any(|l| l.island.module == "swamp") {
            self.swamp.shutdown();
        }
    }

    fn restyle(&self, wid: window::Id) -> Task<Msg> {
        let Some(l) = self.live.get(&wid) else { return Task::none() };
        let layer = self.layer();
        surfaces::style_task(wid, &l.island, l.device.clone(), &self.loaded.theme, &self.look, layer).map(move |r| Msg::Styled(wid, r))
    }

    /// HWNDs das ilhas do módulo `m`.
    fn hwnds(&self, m: &str) -> Vec<frog_devland_win::SurfaceHwnd> {
        self.live.values().filter(|l| l.island.module == m && l.hwnd != 0).filter_map(|l| frog_devland_win::SurfaceHwnd::new(l.hwnd)).collect()
    }

    /// Liga o teclado nas ilhas do módulo que tem um campo de texto aberto (Dev: pesquisa; Task Land:
    /// qualquer campo; Swamp Land: caixa e falas; Agent Land: renomear) e desliga nas outras.
    fn sync_keyboard(&mut self) -> Task<Msg> {
        // Capturas: nunca tira o foco de quem está usando o PC (e a foto não depende dele).
        if debug::active() {
            return Task::none();
        }
        let wanted = [("nilo", self.nilo.keyboard_wanted()), ("tasks", self.tasks.keyboard_wanted()), ("swamp", self.swamp.keyboard_wanted()), ("claude", self.claude.keyboard_wanted())];
        let want = keyboard_owner(wanted, self.kbd);
        if want == self.kbd {
            return Task::none();
        }
        let mut closed = Task::none();
        if let Some(old) = self.kbd.take() {
            frog_devland_win::style::set_keyboard(&self.hwnds(old), false);
            // Outra ilha pediu o teclado: os campos da antiga fecham (não ficam abertos sem receber teclas).
            if want.is_some() {
                let t = self.keyboard_lost(old);
                // A Swamp Land só devolve "solte o foco", que tiraria o do campo novo (e ele, ao focar, já solta os outros).
                if old != "swamp" {
                    closed = t;
                }
            }
        }
        let Some(m) = want else { return closed };
        if frog_devland_win::style::set_keyboard(&self.hwnds(m), true) {
            self.kbd = Some(m);
            return closed;
        }
        // O Windows negou o foco: os campos fecham (sem modo teclado preso).
        Task::batch([closed, self.keyboard_lost(m)])
    }

    /// A ilha com o teclado ficou sem janela (fora da config, sem monitor): o aviso de foco não chega, fecha aqui.
    fn drop_orphan_keyboard(&mut self) -> Task<Msg> {
        match self.kbd {
            Some(m) if !self.live.values().any(|l| l.island.module == m) => {
                self.kbd = None;
                self.keyboard_lost(m)
            }
            _ => Task::none(),
        }
    }

    /// Fecha os campos de texto do módulo `m` (ele ficou sem o teclado).
    fn keyboard_lost(&mut self, m: &str) -> Task<Msg> {
        match m {
            "nilo" => {
                self.nilo.keyboard_lost();
                Task::none()
            }
            "tasks" => self.tasks.keyboard_lost().map(Msg::Tasks),
            "swamp" => self.swamp.keyboard_lost().map(Msg::Swamp),
            "claude" => self.claude.keyboard_lost().map(Msg::Claude),
            _ => Task::none(),
        }
    }

    /// O que a aba Opções precisa da config (fora do `[dev]`).
    fn options_ctx(&self) -> nilo::Ctx {
        use frog_devland_config::{Backdrop, Mode, Renderer};
        let island = self.loaded.config.islands.iter().find(|s| s.module == "nilo").map(|s| (s.id.clone(), s.monitor.key()));
        let t = &self.loaded.theme;
        nilo::Ctx {
            dir: self.dir.clone(),
            island,
            islands: self.loaded.config.islands.clone(),
            mcp: match &self.mcp {
                _ if !self.loaded.config.mcp.enabled => None,
                Some(Ok(p)) => Some(Ok(*p)),
                Some(Err(e)) => Some(Err(e.clone())),
                None => Some(Err(frog_devland_i18n::t!("subindo…", "starting…").into())),
            },
            token: self.loaded.config.mcp.token.clone(),
            codex: self.loaded.config.agents.codex.clone(),
            mode: match t.mode {
                Mode::System => "system",
                Mode::Dark => "dark",
                Mode::Light => "light",
            },
            backdrop: match t.backdrop {
                Backdrop::System => "system",
                Backdrop::Mica => "mica",
                Backdrop::Acrylic => "acrylic",
                Backdrop::None => "none",
            },
            renderer: match t.renderer {
                Renderer::Cpu => "cpu",
                Renderer::Gpu => "gpu",
            },
        }
    }

    /// Camada atual: à frente (atalho), acima do desktop (Win+D) ou no desktop.
    fn layer(&self) -> frog_devland_win::style::Layer {
        if self.front.is_some() { frog_devland_win::style::Layer::Front } else { surfaces::layer(self.desktop_shown) }
    }

    /// Reaplica a camada em todas as ilhas estilizadas.
    fn relayer(&self) -> Task<Msg> {
        let l = self.layer();
        Task::batch(self.live.iter().filter(|(_, x)| x.styled).map(|(id, _)| surfaces::layer_task(*id, l).map(Msg::Layered)).collect::<Vec<_>>())
    }

    /// Grava as áreas novas e põe as ilhas no lugar já (o hot-reload confirma depois).
    fn set_areas(&mut self, changed: layout::Areas) -> Task<Msg> {
        for (id, a) in &changed {
            for s in self.loaded.config.islands.iter_mut().filter(|s| &s.id == id) {
                s.area = Some(*a);
            }
        }
        let ids: Vec<window::Id> = self
            .live
            .iter_mut()
            .filter_map(|(wid, x)| {
                let a = changed.iter().find(|(id, _)| *id == x.island.id)?.1;
                x.island.area = Some(a);
                Some(*wid)
            })
            .collect();
        self.sync_layout();
        let dir = self.dir.clone();
        let save = io(move || frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::Areas(changed)), Msg::AreaSaved);
        Task::batch(ids.into_iter().map(|id| self.restyle(id)).chain([save]).collect::<Vec<_>>())
    }

    /// Retrato das ilhas para o arrasto das bordas e o modo layout, que respondem sem passar pelo iced.
    fn sync_layout(&self) {
        layout::set_world(layout::World {
            look: self.look,
            grid: surfaces::grid(&self.loaded.theme),
            islands: self.wanted(),
            windows: self.live.values().filter(|l| l.hwnd != 0).map(|l| (l.hwnd, l.key())).collect(),
        });
    }

    /// Responde um pedido do MCP (a UI é a dona do store e do estado da Dev).
    fn mcp_call(&mut self, p: mcp::Pending) -> Task<Msg> {
        use serde_json::json;
        let (r, t): (Result<serde_json::Value, String>, Task<Msg>) = match &p.req {
            mcp::Req::Tasks(name, args) => {
                let (r, t) = tasks::mcp::call(&mut self.tasks, name, args);
                (r, t.map(Msg::Tasks))
            }
            mcp::Req::TaskImage(task, i) => (
                tasks::mcp::image_name(&self.tasks, *task, *i).and_then(|n| self.tasks.data_dir().map(|d| json!({ "dir": d.to_string_lossy(), "name": n })).ok_or_else(no_task_dir)),
                Task::none(),
            ),
            mcp::Req::DataDir => (self.tasks.data_dir().map(|d| json!(d.to_string_lossy())).ok_or_else(no_task_dir), Task::none()),
            mcp::Req::AppendImage(task, name) => {
                let (r, t) = tasks::mcp::append_image(&mut self.tasks, *task, name);
                (r, t.map(Msg::Tasks))
            }
            mcp::Req::ArchiveRender(args) => (
                tasks::mcp::archive_render(&self.tasks, args).and_then(|job| serde_json::to_value(job).map_err(|e| e.to_string())),
                Task::none(),
            ),
            mcp::Req::ArchiveApply(id) => {
                let (r, t) = tasks::mcp::archive_apply(&mut self.tasks, *id);
                (r.map(|id| json!({ "ok": true, "id": id })), t.map(Msg::Tasks))
            }
            mcp::Req::Dev(which) => (self.nilo.mcp_snapshot(which).ok_or_else(|| format!("{}: {which}", m!("seção desconhecida", "unknown section"))), Task::none()),
            mcp::Req::Layout => (
                Ok(json!({
                    "grid": { "cols": frog_devland_config::grid::COLS, "rows": frog_devland_config::grid::ROWS },
                    "islands": self.loaded.config.islands.iter().map(|s| json!({ "id": s.id, "module": s.module, "area": s.cells().arr(), "monitor": s.monitor.key(), "visible": s.visible })).collect::<Vec<_>>(),
                })),
                Task::none(),
            ),
        };
        p.respond(r);
        t
    }

    fn restyle_all(&self) -> Task<Msg> {
        Task::batch(self.live.keys().map(|id| self.restyle(*id)).collect::<Vec<_>>())
    }

    /// Ninguém vê as ilhas (cobertas, tela apagada, sessão bloqueada): a coleta da Dev pausa.
    fn paused(&self) -> bool {
        self.covered || !self.screen
    }

    /// Repassa "visível" aos módulos (pausa da coleta da Dev, animações, índice da Claude Land).
    fn sync_visible(&mut self) -> Task<Msg> {
        let v = !self.paused();
        nilo::set_paused(!v);
        self.nilo.set_visible(v);
        self.tasks.set_visible(v);
        let on = self.has_agent_land();
        Task::batch([self.claude.set_visible(v, on).map(Msg::Claude), self.swamp.set_visible(v).map(Msg::Swamp)])
    }

    /// A Agent Land está na config.
    fn has_agent_land(&self) -> bool {
        self.loaded.config.islands.iter().any(|s| s.visible && s.module == "claude")
    }

    /// Manda ao vigia os HWNDs das ilhas (para "coberta").
    fn sync_watch(&self) {
        frog_devland_win::winevents::watch(self.live.values().filter(|l| l.hwnd != 0).map(|l| l.hwnd).collect());
    }

    fn set_look(&mut self) {
        self.look = Look::new(&self.loaded.theme, self.sys);
        self.iced_theme = ui::base(&self.look);
        self.tasks.set_dark(self.look.dark);
        self.claude.set_dark(self.look.dark);
        self.swamp.set_look(self.look.dark, self.look.accent);
        self.sync_layout();
    }
}

fn update(app: &mut App, msg: Msg) -> Task<Msg> {
    match msg {
        // O iced ignora `close` de janela ainda não criada: a ilha dispensada antes de nascer fecha aqui.
        Msg::Opened(wid) if !app.live.contains_key(&wid) => window::close(wid),
        Msg::Opened(wid) => {
            app.opened_after_update();
            // Roteiro de capturas: começa uma vez só (com várias ilhas, cada uma abre a sua janela).
            let start = debug::active() && !std::mem::replace(&mut app.shots_started, true);
            Task::batch([app.restyle(wid), if start { debug::later(Msg::DebugTab(0)) } else { Task::none() }])
        }
        Msg::Styled(wid, r) => {
            let h = match r {
                Ok((h, warn)) => {
                    if let Some(w) = warn {
                        applog::write("aviso", &format!("ilha: {w}"));
                    }
                    h
                }
                Err(e) => {
                    applog::write("erro", &format!("ilha: {e}"));
                    0
                }
            };
            if let Some(l) = app.live.get_mut(&wid) {
                l.styled = true;
                l.hwnd = h;
                // O restyle repõe `NOACTIVATE`: digitando na pesquisa, tira de novo (sem mexer no foco).
                if app.kbd == Some(l.island.module.as_str())
                    && let Some(s) = frog_devland_win::SurfaceHwnd::new(h)
                {
                    frog_devland_win::style::set_noactivate(s, false);
                }
            }
            app.sync_watch();
            app.sync_layout();
            // A cena do Wooglet arredonda os pixels no pixel físico: precisa da escala do monitor da ilha.
            if app.live.get(&wid).is_some_and(|l| l.island.module == "swamp") {
                return window::scale_factor(wid).map(|s| Msg::Swamp(swamp::Msg::Scale(s)));
            }
            Task::none()
        }
        Msg::Layered(r) => {
            if let Err(e) = r {
                applog::write("erro", &format!("camada: {e}"));
            }
            Task::none()
        }
        Msg::Reloaded(r) if r.is_ok() => {
            let Ok(mut loaded) = *r else { return Task::none() };
            test_port(&mut loaded);
            set_language(&loaded);
            // Idioma novo: a skill `/tarefas` instalada acompanha (se ninguém editou), fora da UI.
            if setup::skills_stale() && follows_app() {
                refresh_skills();
            }
            for w in loaded.warnings.iter().filter(|w| !app.loaded.warnings.contains(w)) {
                applog::write("aviso", w);
            }
            let theme_changed = loaded.theme != app.loaded.theme;
            app.loaded = loaded;
            if theme_changed {
                app.set_look();
            }
            // Tema (material/escuro) mudou: o DWM de todas precisa ser reaplicado.
            let t = app.reconcile(theme_changed);
            app.sync_layout();
            Task::batch([t, app.sync_update_mode()])
        }
        // Config inválida: mantém a anterior (erros já foram para o log na thread do watcher).
        Msg::Reloaded(_) => Task::none(),
        Msg::Closed(wid) if app.setup.as_ref().is_some_and(|(id, _)| *id == wid) => {
            // Fechar pelo X na 1ª execução conta como "Pular" (não volta a cada partida).
            let Some((_, mut s)) = app.setup.take() else { return Task::none() };
            if s.wants_close() { Task::none() } else { s.update(setup::Msg::Skip).map(Msg::Setup) }
        }
        Msg::SetupKey(wid, enter) => {
            let Some((id, s)) = app.setup.as_mut().filter(|(id, _)| *id == wid) else { return Task::none() };
            let id = *id;
            let t = s.key(enter).map(Msg::Setup);
            if s.wants_close() {
                app.setup = None;
                return Task::batch([t, window::close(id)]);
            }
            t
        }
        Msg::Setup(m) => {
            let Some((id, s)) = app.setup.as_mut() else { return Task::none() };
            let id = *id;
            let t = s.update(m).map(Msg::Setup);
            if s.wants_close() {
                app.setup = None;
                return Task::batch([t, window::close(id)]);
            }
            t
        }
        Msg::Closed(wid) => {
            app.live.remove(&wid);
            let t = app.drop_orphan_keyboard();
            app.sync_swamp();
            app.sync_watch();
            app.sync_layout();
            t
        }
        Msg::Display(frog_devland_win::display::Event::Displays) => {
            // Monitor entrou/saiu/mudou: abre/fecha cópias (`all`) e reposiciona todas.
            app.reconcile(true)
        }
        Msg::Display(frog_devland_win::display::Event::Theme(t)) => {
            let mut sys = SystemColors {
                dark: t.dark,
                accent: t.accent,
                accent_light: t.accent_light,
                accent_dark: t.accent_dark,
                transparency: t.transparency,
            };
            // Capturas com dados fixos: o azul padrão do Windows 11 (variantes de destaque reais), nunca o do PC.
            if debug::fixture().is_some() {
                sys = SystemColors { dark: t.dark, accent: [0x00, 0x78, 0xD4, 255], accent_light: [0x4C, 0xC2, 0xFF, 255], accent_dark: [0x00, 0x5F, 0xB8, 255], transparency: false };
            }
            if app.sys == Some(sys) {
                return Task::none();
            }
            let (was_dark, was_backdrop) = (app.look.dark, app.look.backdrop);
            app.sys = Some(sys);
            app.set_look();
            // Claro/escuro ou transparência mudam o DWM (material); só a cor de destaque, só redesenha.
            if app.look.dark != was_dark || app.look.backdrop != was_backdrop { app.restyle_all() } else { Task::none() }
        }
        Msg::Display(frog_devland_win::display::Event::Screen(on)) => {
            let was = app.paused();
            app.screen = on;
            if !on {
                // Bloqueou com a grade aberta: o botão pode ser solto lá fora.
                frog_devland_win::overlay::stop();
            }
            log_pause(was, app.paused(), if on { "tela visível" } else { "tela apagada/bloqueada" });
            let v = app.sync_visible();
            let u = if on { app.check_if_stale() } else { Task::none() };
            Task::batch([v, app.sync_keyboard(), u])
        }
        Msg::Win(frog_devland_win::winevents::Event::Covered(c)) => {
            let was = app.paused();
            app.covered = c;
            log_pause(was, app.paused(), if c { "ilhas cobertas" } else { "ilhas visíveis" });
            let v = app.sync_visible();
            Task::batch([v, app.sync_keyboard()])
        }
        Msg::Win(frog_devland_win::winevents::Event::Desktop(d)) => {
            app.desktop_shown = d;
            app.relayer()
        }
        // Trazida pelo atalho: qualquer troca de foco (clique em outra janela) devolve ao desktop. Ignora o
        // que chega logo após o atalho (a própria tecla Windows pode mexer no foco).
        Msg::Win(frog_devland_win::winevents::Event::Foreground) => match app.front {
            Some(t) if t.elapsed() > std::time::Duration::from_millis(400) => {
                app.front = None;
                frog_devland_win::winevents::set_front(false);
                app.relayer()
            }
            _ => Task::none(),
        },
        // Aba Processos › Apps à vista e as janelas mudaram: relista.
        Msg::Win(frog_devland_win::winevents::Event::Windows) if app.live.values().any(|l| l.island.module == "nilo") => app.nilo.windows_changed().map(Msg::Nilo),
        Msg::Win(frog_devland_win::winevents::Event::Windows) => Task::none(),
        Msg::Display(frog_devland_win::display::Event::Hotkey) => {
            app.front = if app.front.is_some() { None } else { Some(std::time::Instant::now()) };
            // À frente: avisa troca de foco; ao voltar, o vigia reavalia a cobertura (jogo por cima → pausa).
            frog_devland_win::winevents::set_front(app.front.is_some());
            if app.front.is_some() {
                // À frente alguém vê a ilha: retoma coleta e animações mesmo se estava "coberta".
                app.covered = false;
                let v = app.sync_visible();
                return Task::batch([v, app.sync_keyboard(), app.relayer()]);
            }
            app.relayer()
        }
        Msg::Display(frog_devland_win::display::Event::HotkeyTaken) => {
            applog::write("aviso", "Win+Shift+D já é usado por outro programa; atalho indisponível");
            Task::none()
        }
        Msg::Resized(wid, size) => {
            match app.live.get(&wid).map(|l| l.island.module.as_str()) {
                Some("nilo") => app.nilo.set_size(size.width, size.height - 2.0 * ui::WIN_PAD),
                Some("tasks") => app.tasks.set_width(size.width),
                _ => {}
            }
            Task::none()
        }
        Msg::Areas(a) => app.set_areas(a),
        Msg::AreaSaved(r) => {
            if let Err(e) = r {
                applog::write("erro", &format!("grade: {e}"));
                // Volta ao que está no disco (lido fora da UI).
                let dir = app.dir.clone();
                return io(move || Box::new(frog_devland_config::load(&dir)), Msg::Reloaded);
            }
            Task::none()
        }
        Msg::Display(frog_devland_win::display::Event::Layout) => {
            if let Err(e) = layout::toggle() {
                applog::write("erro", &format!("modo layout: {e}"));
            }
            Task::none()
        }
        Msg::Rescaled(wid, s) => match app.live.get(&wid) {
            Some(l) if l.island.module == "swamp" => app.swamp.update(swamp::Msg::Scale(s)).map(Msg::Swamp),
            _ => Task::none(),
        },
        Msg::Unfocused(wid) => {
            // Só a ilha que está com o teclado o perde: ao trocar de ilha, o aviso da antiga chega depois da troca.
            let Some(m) = app.kbd.filter(|m| app.live.get(&wid).is_some_and(|l| l.island.module == *m)) else { return Task::none() };
            // Foi para outra cópia da mesma ilha (`monitor = "all"`): o campo segue aberto lá.
            if frog_devland_win::style::any_in_front(&app.hwnds(m)) {
                return Task::none();
            }
            let t = app.keyboard_lost(m);
            Task::batch([t, app.sync_keyboard()])
        }
        Msg::Mcp(p) => app.mcp_call(p),
        Msg::McpStatus(s) => {
            app.mcp = Some(s);
            app.nilo.configure(&app.loaded.config.nilo, app.options_ctx()).map(Msg::Nilo)
        }
        Msg::Tasks(m) => {
            let t = app.tasks.update(m).map(Msg::Tasks);
            Task::batch([t, app.sync_keyboard()])
        }
        Msg::Claude(m) => {
            let t = app.claude.update(m).map(Msg::Claude);
            Task::batch([t, app.sync_keyboard()])
        }
        Msg::Swamp(m) => {
            let t = app.swamp.update(m).map(Msg::Swamp);
            Task::batch([t, app.sync_keyboard()])
        }
        // Pedido da Dev ao Wooglet (ex.: Limpeza › Pedir ao Wooglet).
        Msg::Nilo(nilo::Msg::AskWooglet(text)) => Task::batch([app.swamp.ask(&text).map(Msg::Swamp), app.sync_keyboard()]),
        // Atualização: pedido da Dev e passo terminado.
        Msg::Nilo(nilo::Msg::Update(a)) => app.update_ask(a),
        Msg::Update(e) => app.update_event(e),
        // Opções › Revisar configuração: a janela do assistente, já preenchida.
        Msg::Nilo(nilo::Msg::OpenSetup) => app.open_setup(setup::Mode::Review),
        Msg::Nilo(m) => {
            let env = matches!(m, nilo::Msg::Env(_));
            let t = app.nilo.update(m).map(Msg::Nilo);
            // Ambiente detectado: a distro efetiva pode ter mudado (config com a distro vazia).
            let agents = if env { app.configure_agents() } else { Task::none() };
            Task::batch([t, agents, app.sync_keyboard()])
        }
        Msg::DebugShot(n) => {
            // Dados fixos de novo logo antes da foto: algum dado vivo pode ter chegado depois do passo.
            app.fixture();
            // Cada ilha só até o fim do roteiro dela (depois repetiria a última tela).
            let mut ids: Vec<(window::Id, String)> = app.live.iter().filter(|(_, l)| n < app.module_steps(&l.island.module)).map(|(w, l)| (*w, l.island.id.clone())).collect();
            // Cenário `setup`: a janela de configuração entra no roteiro (uma foto por passo).
            if let Some((id, s)) = &app.setup
                && n < s.debug_steps()
            {
                ids.push((*id, "setup".into()));
            }
            let shots = debug::shots(n, ids);
            let next = if n + 1 < app.debug_steps() {
                debug::later(Msg::DebugTab(n + 1))
            } else if debug::fixture().is_some() {
                debug::later(Msg::DebugDone)
            } else {
                Task::none()
            };
            Task::batch([shots, next])
        }
        Msg::DebugTab(n) => {
            let step = |steps: usize| n.min(steps.saturating_sub(1));
            let mut size = Task::none();
            if let Some((id, s)) = app.setup.as_mut() {
                s.debug_step(n);
                size = window::resize(*id, iced::Size::new(720.0, s.debug_height(n)));
            }
            let t = Task::batch([
                size,
                app.nilo.debug_step(step(app.nilo.debug_steps())).map(Msg::Nilo),
                app.tasks.debug_step(step(app.tasks.debug_steps())).map(Msg::Tasks),
                app.claude.debug_step(step(app.claude.debug_steps())).map(Msg::Claude),
                app.swamp.debug_step(step(app.swamp.debug_steps())).map(Msg::Swamp),
            ]);
            app.fixture();
            Task::batch([t, debug::later(Msg::DebugSettle(n))])
        }
        // Um redesenho a mais antes da foto: a 1ª tela depois de uma troca grande (painel, Markdown) pode sair
        // incompleta no renderer.
        Msg::DebugSettle(n) => {
            app.fixture();
            debug::later(Msg::DebugShot(n))
        }
        Msg::DebugDone => {
            applog::write("info", "capturas com dados fixos: fim do roteiro");
            iced::exit()
        }
    }
}

/// Loga só a troca pausada ↔ ativa (eventos raros).
fn log_pause(was: bool, now: bool, why: &str) {
    if was != now {
        applog::write("info", &format!("coleta {} ({why})", if now { "pausada" } else { "retomada" }));
    }
}

fn view(app: &App, wid: window::Id) -> Element<'_, Msg> {
    let l = &app.look;
    if let Some((_, s)) = app.setup.as_ref().filter(|(id, _)| *id == wid) {
        return ui::window(l, s.view(l).map(Msg::Setup)).into();
    }
    let body: Element<'_, Msg> = match app.live.get(&wid) {
        Some(x) if x.island.module == "nilo" => app.nilo.view(l).map(Msg::Nilo),
        Some(x) if x.island.module == "tasks" => app.tasks.view(l).map(Msg::Tasks),
        Some(x) if x.island.module == "claude" => app.claude.view(l).map(Msg::Claude),
        Some(x) if x.island.module == "swamp" => app.swamp.view(l).map(Msg::Swamp),
        _ => ui::caption(l, "").into(),
    };
    // Rolagem suave (e roda → horizontal quando nada rola na vertical) na janela toda.
    ui::smooth::smooth(ui::window(l, body)).into()
}

fn subscription(app: &App) -> Subscription<Msg> {
    let any = !app.live.is_empty();
    let nilo = app.live.values().any(|l| l.island.module == "nilo");
    let tasks = app.live.values().any(|l| l.island.module == "tasks");
    let claude = app.live.values().any(|l| l.island.module == "claude");
    let swamp = app.live.values().any(|l| l.island.module == "swamp");
    // Dados fixos (capturas comparáveis): sem coleta, vigias, relógios, MCP nem hot-reload.
    let live_data = debug::fixture().is_none();
    let swamp_ui = swamp;
    let (nilo, tasks, claude, swamp) = (nilo && live_data, tasks && live_data, claude && live_data, swamp && live_data);
    Subscription::batch([
        if live_data { Subscription::run_with(app.dir.clone(), watch_config) } else { Subscription::none() },
        window::close_events().map(Msg::Closed),
        if any { window::resize_events().map(|(id, s)| Msg::Resized(id, s)) } else { Subscription::none() },
        if any { Subscription::run(display_events) } else { Subscription::none() },
        // Fora das capturas: outra janela por cima "cobriria" as ilhas e pausaria tudo.
        if any && live_data { Subscription::run(desktop_events) } else { Subscription::none() },
        // Sem a ilha Dev ninguém vê a aba Processos: as janelas deixam de ser vigiadas.
        if nilo { app.nilo.subscription().map(Msg::Nilo) } else { frog_devland_win::winevents::watch_windows(false); Subscription::none() },
        // Um ouvinte só para os eventos de janela: foco perdido (teclado ligado: clicar fora devolve tudo) e
        // escala (a cena do Wooglet arredonda no pixel físico).
        if app.kbd.is_some() || swamp_ui { iced::event::listen_with(window_events) } else { Subscription::none() },
        if tasks { app.tasks.subscription().map(Msg::Tasks) } else { Subscription::none() },
        if claude { app.claude.subscription().map(Msg::Claude) } else { Subscription::none() },
        if swamp { app.swamp.subscription().map(Msg::Swamp) } else { Subscription::none() },
        if app.loaded.config.mcp.enabled && live_data { Subscription::run_with((app.loaded.config.mcp.port, app.loaded.config.mcp.token.clone()), mcp::events) } else { Subscription::none() },
        // Janela de configuração: Enter/Esc e os quadros do "segurar".
        if let Some((_, s)) = &app.setup { Subscription::batch([iced::event::listen_with(setup_keys), s.subscription().map(Msg::Setup)]) } else { Subscription::none() },
        if any { Subscription::run(area_events) } else { Subscription::none() },
    ])
}

/// Watcher → `Msg::Reloaded`. Parse/validação rodam na thread do watcher (fora da UI).
#[allow(clippy::ptr_arg)] // assinatura exigida por `Subscription::run_with` (fn(&D))
fn watch_config(dir: &PathBuf) -> impl iced::futures::Stream<Item = Msg> + use<> {
    let dir = dir.clone();
    iced::stream::channel(4, async move |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        let d = dir.clone();
        let handle = frog_devland_config::watch::spawn(&dir, move || {
            let r = frog_devland_config::load(&d);
            if let Err(errs) = &r {
                applog::write("erro", &format!("config inválida, mantendo a anterior: {}", errs.join(" | ")));
            }
            let _ = tx.unbounded_send(r);
        });
        let _keep = match handle {
            Ok(h) => h,
            Err(e) => {
                applog::write("erro", &format!("hot-reload indisponível: {e}"));
                return;
            }
        };
        while let Some(r) = rx.next().await {
            if out.send(Msg::Reloaded(Box::new(r))).await.is_err() {
                break;
            }
        }
    })
}

/// Thread `devland-display` → `Msg::Display` (monitores, tema do Windows).
fn display_events() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(4, async |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        let _keep = match frog_devland_win::display::spawn(move |e| {
            let _ = tx.unbounded_send(e);
        }) {
            Ok(d) => d,
            Err(e) => {
                applog::write("erro", &format!("monitores/tema: thread indisponível: {e}"));
                return;
            }
        };
        while let Some(e) = rx.next().await {
            if out.send(Msg::Display(e)).await.is_err() {
                break;
            }
        }
    })
}

/// Thread `devland-winevents` → `Msg::Win` (Win+D, ilhas cobertas).
fn desktop_events() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(2, async |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        let _keep = match frog_devland_win::winevents::spawn(move |d| {
            let _ = tx.unbounded_send(d);
        }) {
            Ok(w) => w,
            Err(e) => {
                applog::write("erro", &format!("Win+D: thread indisponível: {e}"));
                return;
            }
        };
        while let Some(d) = rx.next().await {
            if out.send(Msg::Win(d)).await.is_err() {
                break;
            }
        }
    })
}

/// A config do disco era inválida e o app está nos padrões embutidos (o assistente não abre por cima dela).
static CONFIG_FALLBACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Carrega a config inicial; inválida → defaults embutidos (e log).
fn initial(dir: &Path) -> Loaded {
    // MCP da config nova: a porta padrão na do usuário, a de teste nas outras (nunca a mesma).
    let port = frog_devland_config::effective_mcp_port(&frog_devland_config::Mcp::default(), frog_devland_win::app::is_default());
    // Instalação nova nasce com token no MCP (ADR 0007); quem já tem config não muda (o token só é gerado
    // quando não há config).
    let token = if dir.join("config.toml").exists() {
        String::new()
    } else {
        frog_devland_win::system::random_hex(24).unwrap_or_else(|| {
            applog::write("aviso", "não deu para gerar o token do MCP: a config nova fica sem token");
            String::new()
        })
    };
    if let Err(e) = frog_devland_config::ensure_defaults(dir, port, &token) {
        applog::write("erro", &format!("não foi possível criar a config padrão: {e}"));
    }
    let mut loaded = frog_devland_config::load(dir).unwrap_or_else(|errs| {
        applog::write("erro", &format!("config inválida, usando padrão: {}", errs.join(" | ")));
        CONFIG_FALLBACK.store(true, std::sync::atomic::Ordering::Relaxed);
        frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).expect("config padrão embutida é válida (testado)")
    });
    test_port(&mut loaded);
    loaded
}

/// A skill `/tarefas` instalada segue a versão e o idioma do app (se ninguém editou), fora da UI.
fn refresh_skills() {
    let _ = std::thread::Builder::new().name("devland-io".into()).stack_size(256 * 1024).spawn(|| match setup::refresh_skills() {
        Ok(true) => applog::write("info", "skill /tarefas: atualizada"),
        Ok(false) => {}
        Err(e) => applog::write("erro", &format!("skill /tarefas: {e}")),
    });
}

/// Erro de MCP sem a pasta da Task Land.
fn no_task_dir() -> String {
    m!("Task Land sem pasta", "Task Land has no folder").to_owned()
}

/// Este exe pode atualizar os caminhos que o app gravou fora dele (Run, status line)? Decidido uma vez.
fn follows_app() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| !debug::active() && frog_devland_win::app::installed(claude::STATUSLINE_EXE))
}

/// Idioma da interface: `language` da config (`auto` = o do Windows).
fn set_language(loaded: &Loaded) {
    frog_devland_i18n::set(frog_devland_i18n::resolve(&loaded.config.language, frog_devland_win::system::locale_name()));
}

/// Instância de teste com a porta padrão do MCP (config copiada da do usuário): usa a de teste, para nunca
/// atender os agentes registrados na padrão (regra em `effective_mcp_port`, a mesma da ponte do WSL).
fn test_port(loaded: &mut Loaded) {
    loaded.config.mcp.port = frog_devland_config::effective_mcp_port(&loaded.config.mcp, frog_devland_win::app::is_default());
}

/// `--config <dir>` (único argumento aceito).
fn config_arg(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut it = args.into_iter();
    while let Some(k) = it.next() {
        if k == "--config" {
            return it.next().map(PathBuf::from);
        }
    }
    None
}

fn main() -> iced::Result {
    // A instância vem antes de tudo: o log, as pastas e o mutex dependem do nome dela.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let inst = frog_devland_win::app::instance_arg(&args);
    let inst_err = match &inst {
        Ok(n) => frog_devland_win::app::set_instance(n.as_deref()).err(),
        Err(e) => Some(e.clone()),
    };
    if let Some(e) = inst_err {
        // Sem log: o nome é inválido, e o log da padrão não é desta cópia.
        eprintln!("[frog-devland] erro: {e}; esta cópia sai");
        return Ok(());
    }
    // Cada partida fica no log (gravada já): sem ela, um "não iniciou com o Windows" não deixa rastro.
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    applog::write_now("info", &format!("iniciando (pid {}, {exe})", std::process::id()));
    // Sem console (`windows_subsystem`), um pânico sairia sem rastro: vai ao log, gravado já (o processo
    // está morrendo; a fila do log não chegaria ao disco).
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        applog::write_now("erro", &format!("pânico: {info}"));
        default_hook(info);
    }));
    // Atualização: este é o exe novo, na pasta de preparo; troca os arquivos, reabre o app e sai (ADR 0008).
    if updater::is_applier(&args) {
        updater::run_applier(&args, applog::write_now);
        return Ok(());
    }
    // `--config` relativo vira absoluto (o Bloco de Notas abriria o arquivo errado).
    let dir = config_arg(args.iter().cloned()).and_then(|d| std::path::absolute(d).ok());
    let Some(dir) = dir.or_else(frog_devland_win::app::roaming_dir) else {
        applog::write_now("erro", "APPDATA ausente; sem config");
        return Ok(());
    };
    // Instância de teste: sem atalhos globais (são da padrão) e anotada no log; nunca a config da padrão.
    if let Some(n) = frog_devland_win::app::instance() {
        let main_dir = frog_devland_win::system::roaming_app_data().map(|d| d.join(frog_devland_win::app::BASE_NAME));
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if main_dir.is_some_and(|m| canon(&dir).starts_with(canon(&m))) {
            applog::write_now("erro", &format!("instância de teste \"{n}\" com a config da padrão ({}); esta cópia sai", dir.display()));
            return Ok(());
        }
        frog_devland_win::display::set_hotkeys(false);
        applog::write_now("info", &format!("instância de teste \"{n}\": atalhos globais desligados"));
    }
    let _instance = match frog_devland_win::instance::acquire(frog_devland_win::app::mutex_name()) {
        frog_devland_win::instance::Acquired::Mine(l) => l,
        frog_devland_win::instance::Acquired::Taken => {
            applog::write_now("aviso", "o Frog Devland já está rodando; esta cópia sai");
            return Ok(());
        }
        frog_devland_win::instance::Acquired::Failed(e) => {
            applog::write_now("erro", &format!("instância única indisponível ({e}); esta cópia sai"));
            return Ok(());
        }
    };
    let mut loaded = initial(&dir);
    // Config da 0.7.x (v1): backup `config.toml.antes-v1` (sempre o arquivo atual) e migração para a v2 (`[dev]`, nomes
    // novos; valores e comentários ficam). Voltar para a 0.7.x = restaurar o backup.
    let cfg_file = dir.join("config.toml");
    // Link (dotfiles): não migra (gravar trocaria o link por um arquivo); a v1 é lida pelos nomes antigos.
    let is_link = std::fs::symlink_metadata(&cfg_file).is_ok_and(|m| m.file_type().is_symlink());
    if loaded.config.version < frog_devland_config::CONFIG_VERSION && cfg_file.is_file() && is_link {
        applog::write("aviso", "config.toml é um link: fica no formato antigo (a migração para a v2 não mexe em links)");
    } else if loaded.config.version < frog_devland_config::CONFIG_VERSION && cfg_file.is_file() {
        // O arquivo atual é v1 por definição: o backup é sempre este (tmp + rename; um antigo de outro ciclo
        // nunca vale).
        let backup = dir.join("config.toml.antes-v1");
        let tmp = dir.join("config.toml.antes-v1.tmp");
        let len = std::fs::metadata(&cfg_file).map(|m| m.len()).ok();
        let saved = std::fs::copy(&cfg_file, &tmp).ok() == len && std::fs::rename(&tmp, &backup).is_ok() && backup.is_file();
        let _ = std::fs::remove_file(&tmp);
        if saved {
            match frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::MigrateV2) {
                Ok(()) => {
                    applog::write("info", "config migrada para a v2 (backup em config.toml.antes-v1)");
                    // O toast já sai no idioma da config (relida).
                    loaded = initial(&dir);
                    set_language(&loaded);
                    // Convite discreto: quem já usava não cai no assistente, só fica sabendo que ele existe.
                    let _ = std::thread::Builder::new().name("devland-launch".into()).stack_size(256 * 1024).spawn(|| {
                        let _com = frog_devland_win::launch::com_sta();
                        let _ = frog_devland_win::notify::show(
                            frog_devland_i18n::t!("Frog Devland 1.0", "Frog Devland 1.0"),
                            frog_devland_i18n::t!(
                                "Sua configuração foi mantida. Para revisar (agentes de IA, Docker, idioma): Dev › Opções › Revisar configuração.",
                                "Your settings were kept. To review them (AI agents, Docker, language): Dev › Options › Review settings."
                            ),
                        );
                    });
                }
                Err(e) => applog::write("erro", &format!("migração da config v2: {e}")),
            }
        } else {
            applog::write("erro", "migração da config v2 adiada: não deu para gravar o backup");
        }
    }
    for w in &loaded.warnings {
        applog::write("aviso", w);
    }
    set_language(&loaded);
    // Versão nova já baixada: quem instala é o exe dela, com este fechado.
    if update::at_start(&args, loaded.config.update_mode()) {
        return Ok(());
    }
    // Versão nova: o iniciar com o Windows, a status line e a skill `/tarefas`, se já instalados, seguem o app.
    if follows_app() {
        refresh_skills();
        let run = frog_devland_win::registry::autostart_follow_app().map_err(|e| e.message());
        for (what, r) in [("iniciar com o Windows", run), ("status line", claude::statusline_follow_app())] {
            match r {
                Ok(true) => applog::write("info", &format!("{what}: atualizado")),
                Ok(false) => {}
                Err(e) => applog::write("erro", &format!("{what}: {e}")),
            }
        }
    }
    // Config de antes da grade: grava `area` (e a ilha de tarefas) uma vez; ainda fora da UI.
    if loaded.config.needs_migration() {
        match frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::Migrate) {
            Ok(()) => {
                applog::write("info", "config migrada para a grade");
                loaded = initial(&dir);
            }
            Err(e) => applog::write("erro", &format!("migração da grade: {e}")),
        }
    }
    // Renderizador: `theme.renderer`, ou `DEVLAND_RENDERER=cpu|gpu` (medição). O `ICED_BACKEND` herdado é
    // sempre sobrescrito: um Terminal aberto pelo Devland o passa adiante e não pode mandar na config.
    let renderer = match std::env::var("DEVLAND_RENDERER").map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Ok("cpu") => frog_devland_config::Renderer::Cpu,
        Ok("gpu") => frog_devland_config::Renderer::Gpu,
        _ => loaded.theme.renderer,
    };
    frog_devland_win::system::set_iced_backend(renderer.iced_backend());
    ui::set_cpu_renderer(renderer == frog_devland_config::Renderer::Cpu);
    frog_devland_win::style::set_erase_black(renderer == frog_devland_config::Renderer::Gpu);
    applog::write("info", &format!("renderizador: {}", renderer.iced_backend()));
    let family = ui::icons::init(frog_devland_win::system::windows_dir());
    // Notificações do Windows: registra o AppUserModelID (nome "Frog Devland") antes de qualquer toast.
    if let Err(e) = frog_devland_win::notify::register() {
        applog::write("aviso", &format!("notificações indisponíveis: {e}"));
    }
    applog::write("info", &format!("ícones: {family}"));
    iced::daemon(
        move || {
            let look = Look::new(&loaded.theme, None);
            let mut app = App {
                dir: dir.clone(),
                loaded: loaded.clone(),
                sys: None,
                iced_theme: ui::base(&look),
                look,
                live: BTreeMap::new(),
                nilo: nilo::Nilo::default(),
                tasks: tasks::Tasks::default(),
                claude: claude::Claude::default(),
                swamp: swamp::Swamp::default(),
                desktop_shown: false,
                covered: false,
                screen: true,
                front: None,
                kbd: None,
                mcp: None,
                shots_started: false,
                updater: update::Updater::default(),
                applier: update::waiting_applier(&args).map(str::to_owned),
                setup: None,
            };
            app.tasks.set_dark(app.look.dark);
            app.claude.set_dark(app.look.dark);
            app.swamp.set_look(app.look.dark, app.look.accent);
            let task = app.reconcile(false);
            let task = Task::batch([task, app.start_updates(args.iter().any(|a| a == updater::SKIP_ARG))]);
            // 1ª execução (config nova, lida sem erro): o assistente abre junto. Nunca nas capturas.
            let first = app.loaded.config.setup == 0 && app.loaded.config.version >= frog_devland_config::CONFIG_VERSION && !CONFIG_FALLBACK.load(std::sync::atomic::Ordering::Relaxed) && !debug::active();
            // Capturas: o cenário `setup` abre a janela em "Revisar" (todos os passos, inclusive Manutenção).
            let shot_setup = debug::fixture().is_some_and(|s| s == "setup");
            let task = if first || shot_setup { Task::batch([task, app.open_setup(if shot_setup { setup::Mode::Review } else { setup::Mode::First })]) } else { task };
            (app, task)
        },
        update,
        view,
    )
    .executor::<OneThread>()
    .subscription(subscription)
    .title(|app: &App, wid| match &app.setup {
        Some((id, _)) if *id == wid => format!("Frog Devland · {}", frog_devland_i18n::t!("Configuração", "Setup")),
        _ => String::from(frog_devland_win::app::BASE_NAME),
    })
    .default_font(ui::FONT)
    .theme(|app: &App, _| app.iced_theme.clone())
    .style(|app: &App, _| theme::Style { background_color: Color::TRANSPARENT, text_color: app.look.text() })
    .run()
}

/// Grade (borda solta, Salvar do modo layout) → `Msg::Areas`.
fn area_events() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(2, async |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        layout::listen(move |a| {
            let _ = tx.unbounded_send(a);
        });
        while let Some(a) = rx.next().await {
            if out.send(Msg::Areas(a)).await.is_err() {
                return;
            }
        }
    })
}

/// Enter e Esc que nenhum controle usou (a janela de configuração decide se é dela).
fn setup_keys(e: iced::Event, status: iced::event::Status, id: window::Id) -> Option<Msg> {
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    match e {
        iced::Event::Keyboard(KeyPressed { key: Key::Named(Named::Enter), .. }) if status == iced::event::Status::Ignored => Some(Msg::SetupKey(id, true)),
        iced::Event::Keyboard(KeyPressed { key: Key::Named(Named::Escape), .. }) if status == iced::event::Status::Ignored => Some(Msg::SetupKey(id, false)),
        _ => None,
    }
}

/// De quem é o teclado: da ilha que acabou de pedir (`wanted`); sem pedido novo, segue com quem está (`now`). Puro.
fn keyboard_owner(wanted: [(&'static str, bool); 4], now: Option<&'static str>) -> Option<&'static str> {
    let asks = |m: &str| wanted.iter().any(|(n, w)| *n == m && *w);
    wanted.iter().find(|(m, w)| *w && Some(*m) != now).map(|(m, _)| *m).or(now.filter(|m| asks(m)))
}

/// Janela perdeu o foco → `Msg::Unfocused`; escala de uma janela mudou → `Msg::Rescaled`.
fn window_events(e: iced::Event, _: iced::event::Status, id: window::Id) -> Option<Msg> {
    match e {
        iced::Event::Window(window::Event::Unfocused) => (!debug::active()).then_some(Msg::Unfocused(id)),
        iced::Event::Window(window::Event::Rescaled(s)) => Some(Msg::Rescaled(id, s)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{config_arg, keyboard_owner};
    use std::path::PathBuf;

    #[test]
    fn teclado_vai_para_quem_pediu_por_ultimo() {
        let w = |s: bool, c: bool| [("nilo", false), ("tasks", false), ("swamp", s), ("claude", c)];
        assert_eq!(keyboard_owner(w(true, false), None), Some("swamp"));
        assert_eq!(keyboard_owner(w(true, true), Some("swamp")), Some("claude"), "lápis com o chat focado");
        assert_eq!(keyboard_owner(w(true, true), Some("claude")), Some("swamp"), "e o contrário");
        assert_eq!(keyboard_owner(w(true, false), Some("swamp")), Some("swamp"));
        assert_eq!(keyboard_owner(w(false, false), Some("swamp")), None);
    }

    #[test]
    fn cli() {
        let a = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(config_arg(a("--config C:/x")), Some(PathBuf::from("C:/x")));
        assert_eq!(config_arg(a("--foo")), None);
    }
}
