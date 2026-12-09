//! Frog Devland: ilhas flutuantes no desktop (iced daemon), no visual do Windows 11, com hot-reload.
//! Uso: `frog-devland [--config <dir>]`. Config: `%APPDATA%\frog-devland\{config,theme}.toml` (criados no 1º uso).
//! Log: `%LOCALAPPDATA%\frog-devland\frog-devland.log`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod applog;
mod debug;
mod surfaces;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use frog_devland_config::{Island, Loaded, MonitorSel};
use frog_devland_ui::{self as ui, Look, SystemColors};
use iced::futures::executor::ThreadPool;
use iced::futures::{SinkExt, StreamExt};
use iced::window;
use iced::{Color, Element, Subscription, Task, theme};

/// Pausa depois do último evento de largura antes de gravar.
const WIDTH_SETTLE: std::time::Duration = std::time::Duration::from_millis(600);
/// Largura máxima gravada (o validador da config aceita até 1600).
const MAX_WIDTH: u32 = 1600;

/// `Msg::SaveWidth` depois de `d`, sem ocupar o executor (uma thread curta que só dorme).
fn wait_width(d: std::time::Duration) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("devland-width".into()).stack_size(64 * 1024).spawn(move || {
            std::thread::sleep(d);
            let _ = tx.send(());
        });
        let _ = rx.await;
        Msg::SaveWidth
    })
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
    Reloaded(Result<Loaded, Vec<String>>),
    Closed(window::Id),
    /// Monitores ou tema do Windows mudaram.
    Display(frog_devland_win::display::Event),
    /// Win+D ou cobertura das ilhas mudou.
    Win(frog_devland_win::winevents::Event),
    Nilo(nilo::Msg),
    /// Uma janela nossa perdeu o foco (só ouvido com o teclado ligado).
    Unfocused,
    /// Depuração (feature `debug-shot`): capturar as ilhas na aba `n` da Dev e seguir para a próxima.
    DebugShot(usize),
    /// Depuração: ir para a aba `n` da Dev (a captura vem depois).
    DebugTab(usize),
    /// Uma janela mudou de tamanho (o usuário puxou a borda de dentro).
    Resized(window::Id, iced::Size),
    /// Fim da espera para gravar a largura nova.
    SaveWidth,
    /// Resultado de gravar a largura.
    WidthSaved(Result<(), String>),
}

/// Janela viva de uma ilha (uma por monitor com `monitor = "all"`).
struct Live {
    island: Island,
    /// Monitor (`None` = principal).
    device: Option<String>,
    styled: bool,
    /// HWND após o estilo (0 antes): vigiado para "coberta".
    hwnd: isize,
    /// Altura aplicada (DIPs) pelo conteúdo; `None` = ainda a da config.
    height: Option<u32>,
    /// Largura escolhida puxando a borda (DIPs); `None` = a da config.
    width: Option<u32>,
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
    desktop_shown: bool,
    /// Todas as ilhas cobertas por outras janelas.
    covered: bool,
    /// Tela acesa e sessão desbloqueada.
    screen: bool,
    /// Trazida para a frente pelo atalho (desde): sai quando o foco muda.
    front: Option<std::time::Instant>,
    /// Ilhas Dev aceitando teclado agora (pesquisa da aba Processos).
    kbd: bool,
    /// Largura: espera pendente, último evento e a ilha que mudou (grava só depois de parar de arrastar).
    width_pending: bool,
    width_at: std::time::Instant,
    width_island: Option<String>,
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

    /// Fecha as que saíram, reestiliza as mantidas que mudaram (ou todas, com `force`), abre as novas.
    fn reconcile(&mut self, force: bool) -> Task<Msg> {
        let configured = self.nilo.configure(&self.loaded.config.nilo, self.options_ctx()).map(Msg::Nilo);
        let mut wanted: BTreeMap<(String, Option<String>), Island> =
            self.wanted().into_iter().map(|(s, d)| ((s.id.clone(), d), s)).collect();
        let mut tasks = vec![configured];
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
            self.live.insert(id, Live { island, device, styled: false, hwnd: 0, height: None, width: None });
            tasks.push(open.map(Msg::Opened));
        }
        Task::batch(tasks)
    }

    fn restyle(&self, wid: window::Id) -> Task<Msg> {
        let Some(l) = self.live.get(&wid) else { return Task::none() };
        let layer = self.layer();
        surfaces::style_task(wid, &l.island, (l.width, l.height), l.device.clone(), &self.loaded.theme, &self.look, layer).map(move |r| Msg::Styled(wid, r))
    }

    /// Liga/desliga o teclado nas ilhas Dev conforme a pesquisa (`Nilo::keyboard_wanted`).
    fn sync_keyboard(&mut self) {
        let want = self.nilo.keyboard_wanted();
        if want == self.kbd {
            return;
        }
        let hs: Vec<frog_devland_win::SurfaceHwnd> = self.live.values().filter(|l| l.island.module == "nilo" && l.hwnd != 0).filter_map(|l| frog_devland_win::SurfaceHwnd::new(l.hwnd)).collect();
        if frog_devland_win::style::set_keyboard(&hs, want) {
            self.kbd = want;
        } else {
            // O Windows negou o foco: a pesquisa volta ao botão (sem modo teclado preso).
            self.nilo.keyboard_lost();
            self.kbd = false;
        }
    }

    /// Ajusta a altura das janelas da Dev ao conteúdo (só se mudou; antes do estilo, o `Styled` aplica).
    fn fit_dev(&mut self) -> Option<Task<Msg>> {
        let h = self.nilo.wanted_height()?;
        let mut tasks = Vec::new();
        for (wid, l) in self.live.iter_mut().filter(|(_, l)| l.island.module == "nilo") {
            let new = surfaces::fit_height(h, l.island.size[1]);
            if l.height == Some(new) {
                continue;
            }
            l.height = Some(new);
            if l.styled {
                let id = *wid;
                tasks.push(surfaces::resize_task(id, &l.island, l.width, new, l.device.clone(), &self.loaded.theme).map(Msg::Layered));
            }
        }
        // Nada a fazer = nenhuma `Task` (um `batch` vazio ainda ocuparia o executor a cada quadro).
        (!tasks.is_empty()).then(|| Task::batch(tasks))
    }

    /// O que a aba Opções precisa da config (fora do `[nilo]`).
    fn options_ctx(&self) -> nilo::Ctx {
        use frog_devland_config::{Backdrop, Mode, Renderer};
        let island = self.loaded.config.islands.iter().find(|s| s.module == "nilo").map(|s| {
            let m = match s.monitor {
                MonitorSel::Primary => "primary",
                MonitorSel::Secondary => "secondary",
                MonitorSel::All => "all",
            };
            (s.id.clone(), m, s.size, s.anchor.key())
        });
        let t = &self.loaded.theme;
        nilo::Ctx {
            dir: self.dir.clone(),
            island,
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

    /// A janela mudou de tamanho: se a largura mudou (borda puxada), vale para as cópias e é gravada
    /// depois de uma pausa (só a última).
    fn on_resized(&mut self, wid: window::Id, size: iced::Size) -> Task<Msg> {
        let Some(l) = self.live.get(&wid) else { return Task::none() };
        if l.island.module == "nilo" {
            self.nilo.set_width(size.width);
        }
        let w = size.width.round().max(0.0) as u32;
        let current = l.width.unwrap_or(l.island.size[0]);
        if w.abs_diff(current) <= 1 {
            return Task::none();
        }
        let id = l.island.id.clone();
        for x in self.live.values_mut().filter(|x| x.island.id == id) {
            x.width = Some(w);
        }
        // Uma espera só: arrastar gera dezenas de eventos; grava 600 ms depois do último.
        self.width_at = std::time::Instant::now();
        self.width_island = Some(id);
        if self.width_pending {
            return Task::none();
        }
        self.width_pending = true;
        wait_width(WIDTH_SETTLE)
    }

    /// Fim da espera: se ainda houve mudança há pouco, espera o resto; senão grava a largura da ilha que
    /// mudou (`[[island]] size[0]`, até 1600).
    fn save_width(&mut self) -> Task<Msg> {
        let since = self.width_at.elapsed();
        if since < WIDTH_SETTLE {
            return wait_width(WIDTH_SETTLE - since);
        }
        self.width_pending = false;
        let Some(id) = self.width_island.take() else { return Task::none() };
        let Some((size, w)) = self.live.values().find(|l| l.island.id == id).and_then(|l| l.width.map(|w| (l.island.size, w.min(MAX_WIDTH)))) else { return Task::none() };
        if w == size[0] {
            return Task::none();
        }
        let dir = self.dir.clone();
        Task::future(async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            let _ = std::thread::Builder::new().name("devland-io".into()).stack_size(256 * 1024).spawn(move || {
                let _ = tx.send(frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::IslandSize(id, [w, size[1]])));
            });
            Msg::WidthSaved(rx.await.unwrap_or_else(|_| Err("thread".into())))
        })
    }

    fn restyle_all(&self) -> Task<Msg> {
        Task::batch(self.live.keys().map(|id| self.restyle(*id)).collect::<Vec<_>>())
    }

    /// Ninguém vê as ilhas (cobertas, tela apagada, sessão bloqueada): a coleta da Dev pausa.
    fn paused(&self) -> bool {
        self.covered || !self.screen
    }

    /// Manda ao vigia os HWNDs das ilhas (para "coberta").
    fn sync_watch(&self) {
        frog_devland_win::winevents::watch(self.live.values().filter(|l| l.hwnd != 0).map(|l| l.hwnd).collect());
    }

    fn set_look(&mut self) {
        self.look = Look::new(&self.loaded.theme, self.sys);
        self.iced_theme = ui::base(&self.look);
    }
}

fn update(app: &mut App, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Opened(wid) => Task::batch([app.restyle(wid), debug::later(Msg::DebugShot(0))]),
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
            let mut fix = Task::none();
            if let Some(l) = app.live.get_mut(&wid) {
                l.styled = true;
                l.hwnd = h;
                // O restyle repõe `NOACTIVATE`: digitando na pesquisa, tira de novo (sem mexer no foco).
                if app.kbd
                    && l.island.module == "nilo"
                    && let Some(s) = frog_devland_win::SurfaceHwnd::new(h)
                {
                    frog_devland_win::style::set_noactivate(s, false);
                }
                // A medida pode ter chegado enquanto o estilo rodava: reaplica a altura atual.
                if let Some(height) = l.height {
                    fix = surfaces::resize_task(wid, &l.island, l.width, height, l.device.clone(), &app.loaded.theme).map(Msg::Layered);
                }
            }
            app.sync_watch();
            fix
        }
        Msg::Layered(r) => {
            if let Err(e) = r {
                applog::write("erro", &format!("camada: {e}"));
            }
            Task::none()
        }
        Msg::Reloaded(Ok(loaded)) => {
            let theme_changed = loaded.theme != app.loaded.theme;
            app.loaded = loaded;
            if theme_changed {
                app.set_look();
            }
            // Tema (material/escuro) mudou: o DWM de todas precisa ser reaplicado. Teto (`size[1]`) novo: reajusta a altura.
            let t = app.reconcile(theme_changed);
            match app.fit_dev() {
                Some(f) => Task::batch([t, f]),
                None => t,
            }
        }
        // Config inválida: mantém a anterior (erros já foram para o log na thread do watcher).
        Msg::Reloaded(Err(_)) => Task::none(),
        Msg::Closed(wid) => {
            app.live.remove(&wid);
            app.sync_watch();
            Task::none()
        }
        Msg::Display(frog_devland_win::display::Event::Displays) => {
            // Monitor entrou/saiu/mudou: abre/fecha cópias (`all`) e reposiciona todas.
            app.reconcile(true)
        }
        Msg::Display(frog_devland_win::display::Event::Theme(t)) => {
            let sys = SystemColors {
                dark: t.dark,
                accent: t.accent,
                accent_light: t.accent_light,
                accent_dark: t.accent_dark,
                transparency: t.transparency,
            };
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
            log_pause(was, app.paused(), if on { "tela visível" } else { "tela apagada/bloqueada" });
            nilo::set_paused(app.paused());
            app.nilo.set_visible(!app.paused());
            app.sync_keyboard();
            Task::none()
        }
        Msg::Win(frog_devland_win::winevents::Event::Covered(c)) => {
            let was = app.paused();
            app.covered = c;
            log_pause(was, app.paused(), if c { "ilhas cobertas" } else { "ilhas visíveis" });
            nilo::set_paused(app.paused());
            app.nilo.set_visible(!app.paused());
            app.sync_keyboard();
            Task::none()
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
                nilo::set_paused(app.paused());
                app.nilo.set_visible(!app.paused());
                app.sync_keyboard();
            }
            app.relayer()
        }
        Msg::Display(frog_devland_win::display::Event::HotkeyTaken) => {
            applog::write("aviso", "Win+Shift+D já é usado por outro programa; atalho indisponível");
            Task::none()
        }
        Msg::Resized(wid, size) => app.on_resized(wid, size),
        Msg::SaveWidth => app.save_width(),
        Msg::WidthSaved(r) => {
            if let Err(e) = r {
                applog::write("erro", &format!("largura: {e}"));
            }
            Task::none()
        }
        Msg::Unfocused => {
            app.nilo.keyboard_lost();
            app.sync_keyboard();
            Task::none()
        }
        Msg::Nilo(m) => {
            let t = app.nilo.update(m).map(Msg::Nilo);
            app.sync_keyboard();
            match app.fit_dev() {
                Some(f) => Task::batch([t, f]),
                None => t,
            }
        }
        Msg::DebugShot(n) => {
            let shots = debug::shots(n, app.live.keys().copied().collect());
            if n + 1 >= nilo::TAB_COUNT { shots } else { Task::batch([shots, debug::later(Msg::DebugTab(n + 1))]) }
        }
        Msg::DebugTab(n) => Task::batch([app.nilo.jump_to_tab(n).map(Msg::Nilo), debug::later(Msg::DebugShot(n))]),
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
    let body: Element<'_, Msg> = match app.live.get(&wid) {
        Some(x) if x.island.module == "nilo" => app.nilo.view(l).map(Msg::Nilo),
        _ => ui::caption(l, "").into(),
    };
    ui::window(l, body).into()
}

fn subscription(app: &App) -> Subscription<Msg> {
    let any = !app.live.is_empty();
    let nilo = app.live.values().any(|l| l.island.module == "nilo");
    Subscription::batch([
        Subscription::run_with(app.dir.clone(), watch_config),
        window::close_events().map(Msg::Closed),
        if any { window::resize_events().map(|(id, s)| Msg::Resized(id, s)) } else { Subscription::none() },
        if any { Subscription::run(display_events) } else { Subscription::none() },
        if any { Subscription::run(desktop_events) } else { Subscription::none() },
        // Sem a ilha Dev ninguém vê a aba Processos: as janelas deixam de ser vigiadas.
        if nilo { app.nilo.subscription().map(Msg::Nilo) } else { frog_devland_win::winevents::watch_windows(false); Subscription::none() },
        // Teclado ligado (pesquisa): clicar fora da ilha devolve tudo.
        if app.kbd { iced::event::listen_with(unfocused) } else { Subscription::none() },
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
            if out.send(Msg::Reloaded(r)).await.is_err() {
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

/// Carrega a config inicial; inválida → defaults embutidos (e log).
fn initial(dir: &Path) -> Loaded {
    if let Err(e) = frog_devland_config::ensure_defaults(dir) {
        applog::write("erro", &format!("não foi possível criar a config padrão: {e}"));
    }
    frog_devland_config::load(dir).unwrap_or_else(|errs| {
        applog::write("erro", &format!("config inválida, usando padrão: {}", errs.join(" | ")));
        frog_devland_config::parse(frog_devland_config::DEFAULT_CONFIG, frog_devland_config::DEFAULT_THEME).expect("config padrão embutida é válida (testado)")
    })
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
    // `--config` relativo vira absoluto (o Bloco de Notas abriria o arquivo errado).
    let dir = config_arg(std::env::args().skip(1)).and_then(|d| std::path::absolute(d).ok());
    let Some(dir) = dir.or_else(frog_devland_config::default_dir) else {
        applog::write("erro", "APPDATA ausente; sem config");
        return Ok(());
    };
    let Some(_instance) = frog_devland_win::instance::acquire("devland-ilhas") else {
        applog::write("aviso", "o Frog Devland já está rodando");
        return Ok(());
    };
    let loaded = initial(&dir);
    // Renderizador: `theme.renderer`, ou `DEVLAND_RENDERER=cpu|gpu` (medição). O `ICED_BACKEND` herdado é
    // sempre sobrescrito: um Terminal aberto pelo Devland o passa adiante e não pode mandar na config.
    let renderer = match std::env::var("DEVLAND_RENDERER").map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Ok("cpu") => frog_devland_config::Renderer::Cpu,
        Ok("gpu") => frog_devland_config::Renderer::Gpu,
        _ => loaded.theme.renderer,
    };
    frog_devland_win::system::set_iced_backend(renderer.iced_backend());
    ui::set_cpu_renderer(renderer == frog_devland_config::Renderer::Cpu);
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
                desktop_shown: false,
                covered: false,
                screen: true,
                front: None,
                kbd: false,
                width_pending: false,
                width_at: std::time::Instant::now(),
                width_island: None,
            };
            let task = app.reconcile(false);
            (app, task)
        },
        update,
        view,
    )
    .executor::<OneThread>()
    .subscription(subscription)
    .title(|_: &App, _| String::from("frog-devland"))
    .default_font(ui::FONT)
    .theme(|app: &App, _| app.iced_theme.clone())
    .style(|app: &App, _| theme::Style { background_color: Color::TRANSPARENT, text_color: app.look.text() })
    .run()
}


/// Janela perdeu o foco → `Msg::Unfocused`.
fn unfocused(e: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Msg> {
    matches!(e, iced::Event::Window(window::Event::Unfocused)).then_some(Msg::Unfocused)
}

#[cfg(test)]
mod tests {
    use super::config_arg;
    use std::path::PathBuf;

    #[test]
    fn cli() {
        let a = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(config_arg(a("--config C:/x")), Some(PathBuf::from("C:/x")));
        assert_eq!(config_arg(a("--foo")), None);
    }
}
