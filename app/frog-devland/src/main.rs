//! Frog Devland: ilhas flutuantes no desktop (iced daemon), no visual do Windows 11, com hot-reload.
//! Uso: `frog-devland [--config <dir>]`. Config: `%APPDATA%\frog-devland\{config,theme}.toml` (criados no 1º uso).
//! Log: `%LOCALAPPDATA%\frog-devland\frog-devland.log`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod applog;
mod debug;
mod layout;
mod mcp;
mod surfaces;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use frog_devland_config::{Cells, Island, Loaded, MonitorSel};
use frog_devland_ui::{self as ui, Look, SystemColors};
use iced::futures::executor::ThreadPool;
use iced::futures::{SinkExt, StreamExt};
use iced::window;
use iced::{Color, Element, Subscription, Task, theme};

/// Roda `f` numa thread curta `devland-io` (gravações da config) e entrega o resultado como mensagem.
fn io<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) -> Msg + Send + 'static) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("devland-io".into()).stack_size(256 * 1024).spawn(move || {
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
    Reloaded(Result<Loaded, Vec<String>>),
    Closed(window::Id),
    /// Monitores ou tema do Windows mudaram.
    Display(frog_devland_win::display::Event),
    /// Win+D ou cobertura das ilhas mudou.
    Win(frog_devland_win::winevents::Event),
    Nilo(nilo::Msg),
    /// Task Land.
    Tasks(tasks::Msg),
    /// Pedido do servidor MCP à UI.
    Mcp(mcp::Pending),
    /// Servidor MCP subiu (porta) ou falhou.
    McpStatus(Result<u16, String>),
    /// Uma janela nossa perdeu o foco (só ouvido com o teclado ligado).
    Unfocused,
    /// Depuração (feature `debug-shot`): capturar as ilhas na aba `n` da Dev e seguir para a próxima.
    DebugShot(usize),
    /// Depuração: ir para a aba `n` da Dev (a captura vem depois).
    DebugTab(usize),
    /// Uma janela mudou de tamanho (largura repassada à Dev).
    Resized(window::Id, iced::Size),
    /// Arrasto de borda de uma ilha: começo (guia), andamento (prévia), fim (encaixar e empurrar).
    Size(frog_devland_win::style::SizeEvent),
    /// Janela-guia do arrasto pronta (HWND).
    GuideStyled(Result<isize, String>),
    /// Células mais próximas depois do arrasto.
    Snapped(window::Id, Option<Cells>),
    /// Resultado de gravar áreas (borda, modo layout, Opções).
    AreaSaved(Result<(), String>),
    /// Modo layout.
    Layout(layout::Msg),
    /// Janela do modo layout pronta (HWND).
    LayoutStyled(Result<isize, String>),
}

/// Janela viva de uma ilha (uma por monitor com `monitor = "all"`).
struct Live {
    island: Island,
    /// Monitor (`None` = principal).
    device: Option<String>,
    styled: bool,
    /// HWND após o estilo (0 antes): vigiado para "coberta".
    hwnd: isize,
    /// Altura aplicada (DIPs) pelo conteúdo (Dev); `None` = a das células.
    height: Option<u32>,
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
    desktop_shown: bool,
    /// Todas as ilhas cobertas por outras janelas.
    covered: bool,
    /// Tela acesa e sessão desbloqueada.
    screen: bool,
    /// Trazida para a frente pelo atalho (desde): sai quando o foco muda.
    front: Option<std::time::Instant>,
    /// Módulo com o teclado ligado agora (campo de texto aberto).
    kbd: Option<&'static str>,
    /// Modo layout aberto.
    layout: Option<layout::Layout>,
    /// Estado do servidor MCP (`None` = desligado/subindo).
    mcp: Option<Result<u16, String>>,
    /// Ilha com uma borda sendo arrastada (a Dev não ajusta a altura enquanto isso).
    sizing: Option<window::Id>,
    /// Guia do arrasto (só no renderer de CPU: cor-chave).
    guide: Option<layout::Guide>,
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
        let tasks_cfg = self.tasks.configure(&self.dir).map(Msg::Tasks);
        let mut wanted: BTreeMap<(String, Option<String>), Island> =
            self.wanted().into_iter().map(|(s, d)| ((s.id.clone(), d), s)).collect();
        let mut tasks = vec![configured, tasks_cfg];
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
            self.live.insert(id, Live { island, device, styled: false, hwnd: 0, height: None });
            tasks.push(open.map(Msg::Opened));
        }
        Task::batch(tasks)
    }

    fn restyle(&self, wid: window::Id) -> Task<Msg> {
        let Some(l) = self.live.get(&wid) else { return Task::none() };
        let layer = self.layer();
        surfaces::style_task(wid, &l.island, l.height, l.device.clone(), &self.loaded.theme, &self.look, layer).map(move |r| Msg::Styled(wid, r))
    }

    /// HWNDs das ilhas do módulo `m`.
    fn hwnds(&self, m: &str) -> Vec<frog_devland_win::SurfaceHwnd> {
        self.live.values().filter(|l| l.island.module == m && l.hwnd != 0).filter_map(|l| frog_devland_win::SurfaceHwnd::new(l.hwnd)).collect()
    }

    /// Liga o teclado nas ilhas do módulo que tem um campo de texto aberto (Dev: pesquisa; Task Land:
    /// qualquer campo) e desliga nas outras.
    fn sync_keyboard(&mut self) -> Task<Msg> {
        let want = if self.nilo.keyboard_wanted() {
            Some("nilo")
        } else if self.tasks.keyboard_wanted() {
            Some("tasks")
        } else {
            None
        };
        if want == self.kbd {
            return Task::none();
        }
        if let Some(old) = self.kbd.take() {
            frog_devland_win::style::set_keyboard(&self.hwnds(old), false);
        }
        let Some(m) = want else { return Task::none() };
        if frog_devland_win::style::set_keyboard(&self.hwnds(m), true) {
            self.kbd = Some(m);
            return Task::none();
        }
        // O Windows negou o foco: os campos fecham (sem modo teclado preso).
        self.nilo.keyboard_lost();
        self.tasks.keyboard_lost().map(Msg::Tasks)
    }

    /// Ajusta a altura das janelas da Dev ao conteúdo (só se mudou; antes do estilo, o `Styled` aplica).
    fn fit_dev(&mut self) -> Option<Task<Msg>> {
        // Reposicionar no meio de um arrasto desfaria o arrasto; a altura entra no próximo ajuste.
        if self.sizing.is_some() {
            return None;
        }
        let h = self.nilo.wanted_height()?;
        let mut tasks = Vec::new();
        for (wid, l) in self.live.iter_mut().filter(|(_, l)| l.island.module == "nilo") {
            let new = surfaces::fit_height(h);
            if l.height == Some(new) {
                continue;
            }
            l.height = Some(new);
            if l.styled {
                let id = *wid;
                tasks.push(surfaces::resize_task(id, &l.island, Some(new), l.device.clone(), &self.loaded.theme).map(Msg::Layered));
            }
        }
        // Nada a fazer = nenhuma `Task` (um `batch` vazio ainda ocuparia o executor a cada quadro).
        (!tasks.is_empty()).then(|| Task::batch(tasks))
    }

    /// O que a aba Opções precisa da config (fora do `[nilo]`).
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
                None => Some(Err("subindo…".into())),
            },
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

    /// Fim de um arrasto de borda: encaixa nas células mais próximas empurrando as vizinhas
    /// (`grid::push`; ou volta) e grava todas as áreas que mudaram.
    fn snapped(&mut self, wid: window::Id, c: Option<Cells>) -> Task<Msg> {
        let Some(l) = self.live.get(&wid) else { return Task::none() };
        let me = l.island.clone();
        // A Dev tem a altura do conteúdo: a altura arrastada não conta, ficam as linhas de antes.
        let c = c.map(|c| if l.height.is_some() { Cells { y: me.cells().y, h: me.cells().h, ..c } } else { c });
        let neighbors: Vec<Island> = self.loaded.config.islands.iter().filter(|s| s.visible && s.id != me.id && s.shares_monitor(&me)).cloned().collect();
        let others: Vec<Cells> = neighbors.iter().map(Island::cells).collect();
        let pushed = c.and_then(|c| frog_devland_config::grid::push(me.cells(), c, &others, frog_devland_ui::grid::MIN_PUSHED));
        let Some((n, out)) = pushed.filter(|(n, _)| *n != me.cells()) else { return self.restyle(wid) };
        let mut changed: Vec<(String, [u8; 4])> = vec![(me.id.clone(), n.arr())];
        changed.extend(neighbors.iter().zip(out).filter(|(s, c)| s.cells() != *c).map(|(s, c)| (s.id.clone(), c.arr())));
        // Já na memória (o hot-reload confirma depois): reposiciona todas as cópias agora.
        for (id, a) in &changed {
            for s in self.loaded.config.islands.iter_mut().filter(|s| &s.id == id) {
                s.area = Some(*a);
            }
        }
        let ids: Vec<window::Id> = self.live.iter_mut().filter_map(|(wid, x)| {
            let a = changed.iter().find(|(id, _)| *id == x.island.id)?.1;
            x.island.area = Some(a);
            Some(*wid)
        }).collect();
        let dir = self.dir.clone();
        let save = io(move || frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::Areas(changed)), Msg::AreaSaved);
        Task::batch(ids.into_iter().map(|id| self.restyle(id)).chain([save]).collect::<Vec<_>>())
    }

    /// Começo de um arrasto de borda: abre a guia no monitor da ilha (só na CPU: a cor-chave não vale no wgpu).
    fn size_start(&mut self, raw: isize) -> Task<Msg> {
        let Some((wid, l)) = self.live.iter().find(|(_, l)| l.hwnd == raw && l.hwnd != 0) else { return Task::none() };
        let wid = *wid;
        self.sizing = Some(wid);
        if !ui::cpu_renderer() || self.guide.is_some() {
            return Task::none();
        }
        let (device, id) = (l.device.clone(), l.island.id.clone());
        let Some(work) = frog_devland_win::monitors::work_area(device.as_deref()) else { return Task::none() };
        let items: Vec<ui::grid::GridItem> = self.wanted().into_iter().filter(|(_, d)| *d == device).map(|(s, _)| ui::grid::GridItem::from_island(&s)).collect();
        let Some(me) = items.iter().position(|it| it.id == id) else { return Task::none() };
        let (gw, open) = window::open(surfaces::window_settings());
        self.guide = Some(layout::Guide { wid: gw, island: wid, work, items, me, preview: None, want: None, gap: f32::from(self.loaded.theme.space.edge) });
        let dark = self.look.dark;
        open.then(move |_| surfaces::guide_task(gw, device.clone(), dark)).map(Msg::GuideStyled)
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
                tasks::mcp::image_name(&self.tasks, *task, *i).and_then(|n| self.tasks.data_dir().map(|d| json!({ "dir": d.to_string_lossy(), "name": n })).ok_or_else(|| "Task Land sem pasta".to_owned())),
                Task::none(),
            ),
            mcp::Req::DataDir => (self.tasks.data_dir().map(|d| json!(d.to_string_lossy())).ok_or_else(|| "Task Land sem pasta".to_owned()), Task::none()),
            mcp::Req::AppendImage(task, name) => {
                let (r, t) = tasks::mcp::append_image(&mut self.tasks, *task, name);
                (r, t.map(Msg::Tasks))
            }
            mcp::Req::Dev(which) => (self.nilo.mcp_snapshot(which).ok_or_else(|| format!("seção desconhecida: {which}")), Task::none()),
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

    /// Abre/fecha o modo layout.
    fn toggle_layout(&mut self) -> Task<Msg> {
        if let Some(l) = self.layout.take() {
            return Task::batch(l.windows.keys().map(|id| window::close(*id)).collect::<Vec<_>>());
        }
        let (l, opens) = layout::Layout::open(&self.wanted(), f32::from(self.loaded.theme.space.edge));
        self.layout = Some(l);
        let look = self.look;
        Task::batch(opens.into_iter().map(move |(id, device, open)| open.then(move |_| surfaces::overlay_task(id, device.clone(), &look)).map(Msg::LayoutStyled)).collect::<Vec<_>>())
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
        self.tasks.set_dark(self.look.dark);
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
                if app.kbd == Some(l.island.module.as_str())
                    && let Some(s) = frog_devland_win::SurfaceHwnd::new(h)
                {
                    frog_devland_win::style::set_noactivate(s, false);
                }
                // A medida pode ter chegado enquanto o estilo rodava: reaplica a altura atual.
                if let Some(height) = l.height {
                    fix = surfaces::resize_task(wid, &l.island, Some(height), l.device.clone(), &app.loaded.theme).map(Msg::Layered);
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
            // Ilha fechada no meio de um arrasto: o `End` não vem mais; solta a guia e o ajuste da Dev.
            let orphan = app.sizing == Some(wid) || app.guide.as_ref().is_some_and(|g| g.island == wid);
            if orphan {
                app.sizing = None;
                if let Some(g) = app.guide.take() {
                    return window::close(g.wid);
                }
            }
            if let Some(l) = app.layout.as_mut() {
                l.windows.remove(&wid);
            }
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
            app.tasks.set_visible(!app.paused());
            app.sync_keyboard()
        }
        Msg::Win(frog_devland_win::winevents::Event::Covered(c)) => {
            let was = app.paused();
            app.covered = c;
            log_pause(was, app.paused(), if c { "ilhas cobertas" } else { "ilhas visíveis" });
            nilo::set_paused(app.paused());
            app.nilo.set_visible(!app.paused());
            app.tasks.set_visible(!app.paused());
            app.sync_keyboard()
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
                app.tasks.set_visible(!app.paused());
                return Task::batch([app.sync_keyboard(), app.relayer()]);
            }
            app.relayer()
        }
        Msg::Display(frog_devland_win::display::Event::HotkeyTaken) => {
            applog::write("aviso", "Win+Shift+D já é usado por outro programa; atalho indisponível");
            Task::none()
        }
        Msg::Resized(wid, size) => {
            match app.live.get(&wid).map(|l| l.island.module.as_str()) {
                Some("nilo") => app.nilo.set_width(size.width),
                Some("tasks") => app.tasks.set_width(size.width),
                _ => {}
            }
            Task::none()
        }
        Msg::Size(frog_devland_win::style::SizeEvent::Start(raw)) => app.size_start(raw),
        Msg::Size(frog_devland_win::style::SizeEvent::Sizing(raw, r)) => {
            let g = surfaces::grid(&app.loaded.theme);
            if let Some(gd) = app.guide.as_mut()
                && let Some(l) = app.live.get(&gd.island).filter(|l| l.hwnd == raw)
            {
                let (x, y, w, h) = frog_devland_win::monitors::snap_tuple(gd.work, g, r);
                let old = gd.items[gd.me].cells;
                // A Dev tem a altura do conteúdo: só as colunas contam.
                let want = if l.height.is_some() { Cells { x, w, ..old } } else { Cells { x, y, w, h } };
                gd.set_want(want);
            }
            Task::none()
        }
        Msg::Size(frog_devland_win::style::SizeEvent::End(raw)) => {
            // Só o fim do arrasto da ilha que começou (outras janelas nossas também têm a subclass).
            let Some((wid, l)) = app.live.iter().find(|(id, l)| l.hwnd == raw && l.hwnd != 0 && app.sizing == Some(**id)) else { return Task::none() };
            let wid = *wid;
            let snap = surfaces::snap_task(wid, &app.loaded.theme, l.device.clone()).map(move |c| Msg::Snapped(wid, c));
            app.sizing = None;
            let close = app.guide.take().map_or_else(Task::none, |g| window::close(g.wid));
            Task::batch([close, snap])
        }
        Msg::GuideStyled(Ok(_)) => Task::none(),
        Msg::GuideStyled(Err(e)) => {
            applog::write("erro", &format!("guia do arrasto: {e}"));
            app.guide.take().map_or_else(Task::none, |g| window::close(g.wid))
        }
        Msg::Snapped(wid, c) => app.snapped(wid, c),
        Msg::AreaSaved(r) => {
            if let Err(e) = r {
                applog::write("erro", &format!("grade: {e}"));
                // Volta ao que está no disco (lido fora da UI).
                let dir = app.dir.clone();
                return io(move || frog_devland_config::load(&dir), Msg::Reloaded);
            }
            Task::none()
        }
        Msg::Display(frog_devland_win::display::Event::Layout) => app.toggle_layout(),
        Msg::LayoutStyled(Ok(_)) => Task::none(),
        Msg::LayoutStyled(Err(e)) => {
            applog::write("erro", &format!("modo layout: {e}"));
            // Só fecha se ainda estiver aberto (o erro de outro monitor não pode reabrir).
            if app.layout.is_some() { app.toggle_layout() } else { Task::none() }
        }
        Msg::Layout(m) => {
            let Some(l) = app.layout.as_mut() else { return Task::none() };
            match l.update(m) {
                layout::Outcome::None => Task::none(),
                layout::Outcome::Close => app.toggle_layout(),
                layout::Outcome::Save(v) => {
                    let dir = app.dir.clone();
                    let save = io(move || frog_devland_config::edit::apply(&dir, &frog_devland_config::edit::Change::Areas(v)), Msg::AreaSaved);
                    Task::batch([app.toggle_layout(), save])
                }
            }
        }
        Msg::Unfocused => {
            app.nilo.keyboard_lost();
            let t = app.tasks.keyboard_lost().map(Msg::Tasks);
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
        Msg::Nilo(m) => {
            let t = Task::batch([app.nilo.update(m).map(Msg::Nilo), app.sync_keyboard()]);
            match app.fit_dev() {
                Some(f) => Task::batch([t, f]),
                None => t,
            }
        }
        Msg::DebugShot(n) => {
            let shots = debug::shots(n, app.live.keys().copied().collect());
            if n + 1 >= nilo::TAB_COUNT { shots } else { Task::batch([shots, debug::later(Msg::DebugTab(n + 1))]) }
        }
        Msg::DebugTab(n) => Task::batch([app.nilo.jump_to_tab(n).map(Msg::Nilo), app.tasks.debug_open(n).map(Msg::Tasks), debug::later(Msg::DebugShot(n))]),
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
    if let Some(v) = app.layout.as_ref().and_then(|x| x.view(l, wid)) {
        return v.map(Msg::Layout);
    }
    if let Some(g) = app.guide.as_ref().filter(|g| g.wid == wid) {
        return g.view(l).map(Msg::Layout);
    }
    let body: Element<'_, Msg> = match app.live.get(&wid) {
        Some(x) if x.island.module == "nilo" => app.nilo.view(l).map(Msg::Nilo),
        Some(x) if x.island.module == "tasks" => app.tasks.view(l).map(Msg::Tasks),
        _ => ui::caption(l, "").into(),
    };
    // Rolagem suave (e roda → horizontal quando nada rola na vertical) na janela toda.
    ui::smooth::smooth(ui::window(l, body)).into()
}

fn subscription(app: &App) -> Subscription<Msg> {
    let any = !app.live.is_empty();
    let nilo = app.live.values().any(|l| l.island.module == "nilo");
    let tasks = app.live.values().any(|l| l.island.module == "tasks");
    Subscription::batch([
        Subscription::run_with(app.dir.clone(), watch_config),
        window::close_events().map(Msg::Closed),
        if any { window::resize_events().map(|(id, s)| Msg::Resized(id, s)) } else { Subscription::none() },
        if any { Subscription::run(display_events) } else { Subscription::none() },
        if any { Subscription::run(desktop_events) } else { Subscription::none() },
        // Sem a ilha Dev ninguém vê a aba Processos: as janelas deixam de ser vigiadas.
        if nilo { app.nilo.subscription().map(Msg::Nilo) } else { frog_devland_win::winevents::watch_windows(false); Subscription::none() },
        // Teclado ligado (pesquisa): clicar fora da ilha devolve tudo.
        if app.kbd.is_some() { iced::event::listen_with(unfocused) } else { Subscription::none() },
        if tasks { app.tasks.subscription().map(Msg::Tasks) } else { Subscription::none() },
        if app.loaded.config.mcp.enabled { Subscription::run_with(app.loaded.config.mcp.port, mcp::events) } else { Subscription::none() },
        if any { Subscription::run(sized_events) } else { Subscription::none() },
        if app.layout.is_some() { iced::event::listen_with(layout_keys) } else { Subscription::none() },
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
    let mut loaded = initial(&dir);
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
                desktop_shown: false,
                covered: false,
                screen: true,
                front: None,
                kbd: None,
                layout: None,
                mcp: None,
                sizing: None,
                guide: None,
            };
            app.tasks.set_dark(app.look.dark);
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


/// Enter/Esc no modo layout.
fn layout_keys(e: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Msg> {
    use iced::keyboard::{Event as K, Key, key::Named};
    match e {
        iced::Event::Keyboard(K::KeyPressed { key: Key::Named(Named::Enter), .. }) => Some(Msg::Layout(layout::Msg::Save)),
        iced::Event::Keyboard(K::KeyPressed { key: Key::Named(Named::Escape), .. }) => Some(Msg::Layout(layout::Msg::Cancel)),
        _ => None,
    }
}

/// Arrasto de borda (subclass da ilha) → `Msg::Size`. O ouvinte do Win32 é fixo; cada assinatura troca o
/// canal para onde ele manda.
fn sized_events() -> impl iced::futures::Stream<Item = Msg> {
    type Sink = iced::futures::channel::mpsc::UnboundedSender<frog_devland_win::style::SizeEvent>;
    static SINK: std::sync::Mutex<Option<Sink>> = std::sync::Mutex::new(None);
    iced::stream::channel(2, async |mut out: iced::futures::channel::mpsc::Sender<Msg>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        *SINK.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tx);
        frog_devland_win::style::on_size_event(|h| {
            if let Some(tx) = SINK.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
                let _ = tx.unbounded_send(h);
            }
        });
        use frog_devland_win::style::SizeEvent;
        // `WM_SIZING` chega a cada movimento do mouse: junta o que acumulou (fica o último retângulo) e
        // descarta retângulos repetidos; `Start`/`End` passam na ordem.
        let mut last = None;
        while let Some(first) = rx.next().await {
            let mut batch = vec![first];
            while let Ok(e) = rx.try_recv() {
                if let (Some(SizeEvent::Sizing(..)), SizeEvent::Sizing(..)) = (batch.last(), e) {
                    batch.pop();
                }
                batch.push(e);
            }
            for e in batch {
                match e {
                    SizeEvent::Sizing(_, r) if last == Some(r) => continue,
                    SizeEvent::Sizing(_, r) => last = Some(r),
                    _ => last = None,
                }
                if out.send(Msg::Size(e)).await.is_err() {
                    return;
                }
            }
        }
    })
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
