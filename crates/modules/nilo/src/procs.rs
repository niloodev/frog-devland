//! Aba Processos: sub-abas Apps (janelas da barra e bandeja, por evento; menu nativo no botão direito),
//! Processos (todos, agrupados por `.exe`; segurar encerra o grupo) e Serviços (iniciar/parar, UAC se
//! preciso). Pesquisa com teclado só enquanto digita. Ícones e descrições: fora da UI, só à vista, em cache.
use crate::actions;
use frog_devland_i18n::t;
use frog_devland_win::RawHwnd;
use frog_devland_win::appicon::Rgba;
use frog_devland_win::apps::{AppWindow, WindowOp};
use frog_devland_win::menu::Item;
use frog_devland_win::procs::Proc;
use frog_devland_win::services::{Service, State as SvcState};
use frog_devland_win::tray::TrayApp;
use iced::Task;
use iced::widget::image::Handle;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Teto do cache de ícones/descrições (passou: fica só o que está à vista).
const CACHE_MAX: usize = 384;
/// Ícones pedidos por leitura.
const BATCH: usize = 32;
/// Lado do ícone lido (px): desenhado a 20–24 DIP, nítido até 200%.
pub const ICON_PX: u32 = 48;
/// Quanto o aviso de erro fica à vista.
pub const ERROR_FOR: Duration = Duration::from_secs(5);
/// Iniciar/parar um serviço: some do "em curso" quando o estado assenta, ou depois disso.
const SVC_TIMEOUT: Duration = Duration::from_secs(30);

/// Processos que não se encerram pela ilha (derrubariam a sessão ou não aceitam). O `tools::kill` também
/// recusa qualquer processo marcado crítico pelo Windows.
const CRITICAL: [&str; 17] = [
    "System", "Registry", "Secure System", "Memory Compression", "MemCompression", "smss.exe", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe", "LsaIso.exe",
    "winlogon.exe", "svchost.exe", "fontdrvhost.exe", "dwm.exe", "sihost.exe", "conhost.exe",
];

/// `name` é um processo crítico (ou o próprio Frog Devland).
pub fn is_critical(name: &str) -> bool {
    CRITICAL.iter().any(|c| c.eq_ignore_ascii_case(name)) || own_exe().is_some_and(|me| me.eq_ignore_ascii_case(name))
}

fn own_exe() -> Option<&'static str> {
    static ME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ME.get_or_init(|| std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))).as_deref()
}

/// Sub-aba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sub {
    /// Apps na barra.
    #[default]
    Apps,
    /// Processos agrupados.
    Procs,
    /// Serviços do Windows.
    Services,
}

/// Id da caixa de pesquisa (foco programático).
pub const SEARCH_ID: &str = "procs-search";

/// `hay` contém `needle` já em minúsculas (sem diferenciar maiúsculas). Puro.
pub fn matches(hay: &str, needle: &str) -> bool {
    needle.is_empty() || hay.to_lowercase().contains(needle)
}

/// Ordem dos serviços: em execução primeiro, depois pelo nome de exibição. Puro.
pub fn sort_services(v: &mut [Service]) {
    v.sort_by_cached_key(|s| (s.state != SvcState::Running, s.display.to_lowercase()));
}

/// Ordem da lista de processos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// CPU, maior primeiro.
    #[default]
    Cpu,
    /// Memória, maior primeiro.
    Mem,
}

/// Processos de um mesmo executável.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Nome do executável (`chrome.exe`), chave do grupo.
    pub name: String,
    /// Caminho (do primeiro que deixou ler).
    pub exe: Option<PathBuf>,
    /// PIDs.
    pub pids: Vec<u32>,
    /// CPU somada (0..1).
    pub cpu: f32,
    /// Memória somada (bytes).
    pub mem: u64,
}

/// Grupo mostrado, com os textos já formatados (a view só empresta).
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// O grupo.
    pub g: Group,
    /// "12%".
    pub cpu: String,
    /// "340 MB".
    pub mem: String,
    /// "(12)" ou vazio.
    pub count: String,
    /// Não se encerra pela ilha.
    pub critical: bool,
}

impl Shown {
    fn new(g: Group) -> Self {
        let count = if g.pids.len() > 1 { format!("({})", g.pids.len()) } else { String::new() };
        Self { cpu: crate::pct(g.cpu), mem: mem(g.mem), count, critical: is_critical(&g.name), g }
    }
}

/// Agrupa por nome do executável (sem diferenciar maiúsculas). Puro.
pub fn group(v: Vec<Proc>) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::with_capacity(v.len() / 2);
    for p in v {
        // Poucos grupos (~150): busca linear sem alocar chave por processo.
        match out.iter_mut().find(|g| g.name.eq_ignore_ascii_case(&p.name)) {
            Some(g) => {
                g.pids.push(p.pid);
                g.cpu += p.cpu;
                g.mem += p.mem;
                if g.exe.is_none() {
                    g.exe = p.exe;
                }
            }
            None => out.push(Group { name: p.name, exe: p.exe, pids: vec![p.pid], cpu: p.cpu, mem: p.mem }),
        }
    }
    out
}

/// Ordena no lugar por `sort`, maior primeiro (empate: a outra medida, depois o nome). Puro.
pub fn sort(v: &mut [Group], sort: Sort) {
    v.sort_by(|a, b| {
        let (x, y) = match sort {
            Sort::Cpu => (b.cpu.total_cmp(&a.cpu), b.mem.cmp(&a.mem)),
            Sort::Mem => (b.mem.cmp(&a.mem), b.cpu.total_cmp(&a.cpu)),
        };
        x.then(y).then_with(|| a.name.cmp(&b.name))
    });
}

/// Ícone a ler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconKey {
    /// Ícone do executável.
    Exe(PathBuf),
    /// Ícone da janela (HWND, processo dono para revalidar, `.exe` como reserva).
    Window(RawHwnd, u32, Option<PathBuf>),
}

/// Ids do menu do botão direito.
mod menu_id {
    pub(super) const ACTIVATE: u32 = 1;
    pub(super) const MINIMIZE: u32 = 2;
    pub(super) const MAXIMIZE: u32 = 3;
    pub(super) const RESTORE: u32 = 4;
    pub(super) const NEW: u32 = 5;
    pub(super) const LOCATION: u32 = 6;
    pub(super) const CLOSE: u32 = 7;
    pub(super) const KILL: u32 = 8;
}

/// Mensagens da aba.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Trocar de sub-aba.
    Sub(Sub),
    /// Trocar a ordem.
    Sort(Sort),
    /// Amostra da coleta.
    Sample(Vec<Proc>),
    /// Janelas mudaram: relistar.
    WindowsChanged,
    /// Janelas da barra e apps da bandeja lidos.
    Listed(Vec<AppWindow>, Vec<TrayApp>),
    /// Clique num app da bandeja: abrir (PID).
    TrayOpen(u32),
    /// Botão direito num app da bandeja: menu (PID).
    TrayMenu(u32),
    /// Item escolhido no menu da bandeja (PID, id; 0 = nada).
    TrayPicked(u32, u32),
    /// Ícones e descrições lidos.
    Loaded(Vec<(IconKey, Option<Rgba>)>, Vec<(PathBuf, Option<String>)>),
    /// Clique: trazer para frente.
    Activate(RawHwnd),
    /// Botão direito: menu.
    Menu(RawHwnd),
    /// Item escolhido no menu (0 = fechou sem escolher).
    Picked(RawHwnd, u32),
    /// Fim de um "encerrar": quantos foram negados (processo de administrador).
    Killed(usize),
    /// Clique na caixa de pesquisa: liga o teclado e foca o campo.
    SearchStart,
    /// Texto da pesquisa.
    SearchInput(String),
    /// Limpar a pesquisa.
    SearchClear,
    /// Enter, Esc, clique fora: devolve o teclado.
    SearchEnd,
    /// Serviços lidos pela coleta.
    Services(Vec<Service>),
    /// ▷ num serviço parado.
    SvcStart(String),
    /// Fim de iniciar/parar (nome, erro).
    SvcDone(String, Option<String>),
}

/// Estado da aba.
#[derive(Debug, Default)]
pub struct Procs {
    /// Sub-aba atual.
    pub sub: Sub,
    /// Ordem.
    pub sort: Sort,
    /// Todos os grupos da última amostra (ordenados por `sort`).
    all: Vec<Group>,
    /// Os mostrados (filtrados pela pesquisa); `None` = ainda sem amostra.
    pub shown: Option<Vec<Shown>>,
    /// Processos na última amostra.
    pub count: usize,
    /// Janelas da barra (ordem estável: as novas no fim); `None` = ainda não lidas.
    pub apps: Option<Vec<AppWindow>>,
    /// Apps só na bandeja (sem janela na barra), na ordem dos processos.
    pub tray: Vec<TrayApp>,
    listing: bool,
    again: bool,
    exe_icons: HashMap<PathBuf, Option<Handle>>,
    win_icons: HashMap<RawHwnd, Option<Handle>>,
    /// Descrição do `.exe` ("Google Chrome").
    descs: HashMap<PathBuf, Option<String>>,
    loading: bool,
    menu_open: bool,
    /// Aviso temporário (erro ao encerrar).
    pub error: Option<(String, Instant)>,
    /// Pesquisa de Processos e de Serviços (minúsculas para comparar ficam em `*_needle`).
    pub proc_query: String,
    pub svc_query: String,
    proc_needle: String,
    svc_needle: String,
    /// Digitando (a ilha aceita teclado enquanto isso).
    pub typing: bool,
    /// Serviços (ordenados) e os índices que passam na pesquisa; `None` = ainda não lidos.
    pub services: Option<Vec<Service>>,
    pub svc_shown: Vec<usize>,
    /// Serviços com iniciar/parar em curso (desde).
    pub svc_busy: Vec<(String, Instant, bool)>,
}

impl Procs {
    /// Esperando o 1º dado da sub-aba à vista (esqueleto).
    pub fn busy(&self) -> bool {
        match self.sub {
            Sub::Apps => self.apps.is_none(),
            Sub::Procs => self.shown.is_none(),
            Sub::Services => self.services.is_none(),
        }
    }

    /// Troca a pesquisa da sub-aba atual e refiltra.
    fn set_query(&mut self, q: String) {
        let needle = q.trim().to_lowercase();
        if self.sub == Sub::Services {
            self.svc_query = q;
            self.svc_needle = needle;
            self.refilter_services();
        } else {
            self.proc_query = q;
            self.proc_needle = needle;
            if self.shown.is_some() {
                self.reshow();
            }
        }
    }

    /// Texto da pesquisa da sub-aba atual.
    pub fn query(&self) -> &str {
        if self.sub == Sub::Services { &self.svc_query } else { &self.proc_query }
    }

    fn refilter_services(&mut self) {
        let n = &self.svc_needle;
        self.svc_shown = self.services.iter().flatten().enumerate().filter(|(_, s)| n.is_empty() || matches(&s.display, n) || matches(&s.name, n)).map(|(i, _)| i).collect();
    }

    /// Serviço `name` com ação em curso.
    pub fn svc_pending(&self, name: &str) -> bool {
        self.svc_busy.iter().any(|(n, t, _)| n == name && t.elapsed() < SVC_TIMEOUT)
    }

    /// Serviço que pode parar agora (existe, aceita parar, nada em curso).
    pub fn can_stop_service(&self, name: &str) -> bool {
        !self.svc_pending(name) && self.services.iter().flatten().any(|s| s.name == name && s.state == SvcState::Running && s.stoppable)
    }

    /// Inicia/para `name` (já conferido): marca em curso e roda fora da UI.
    pub fn service_action(&mut self, name: String, start: bool) -> Task<Msg> {
        self.svc_busy.push((name.clone(), Instant::now(), start));
        actions::service(name.clone(), start).map(move |e| Msg::SvcDone(name.clone(), e))
    }

    /// Ao abrir a aba: lista as janelas se for a sub-aba Apps.
    pub fn ensure(&mut self) -> Task<Msg> {
        if self.sub == Sub::Apps { self.relist() } else { Task::none() }
    }

    fn relist(&mut self) -> Task<Msg> {
        if self.listing {
            self.again = true;
            return Task::none();
        }
        self.listing = true;
        actions::bg(|| {
            let w = frog_devland_win::apps::list();
            // Bandeja = só os que não têm janela na barra (esses já aparecem em Janelas).
            let skip: Vec<PathBuf> = w.iter().filter_map(|x| x.exe.clone()).collect();
            let t = frog_devland_win::tray::running(&skip);
            Msg::Listed(w, t)
        })
    }

    /// Nome de um `.exe` para mostrar: descrição, senão o nome sem `.exe`.
    pub fn exe_label<'a>(&'a self, exe: &'a Path) -> &'a str {
        self.descs.get(exe).and_then(Option::as_deref).unwrap_or_else(|| exe.file_stem().and_then(|s| s.to_str()).unwrap_or("?"))
    }

    /// Ícone do `.exe` em cache (`None` = sem ícone/ainda não lido: glifo genérico).
    pub fn exe_icon(&self, p: &Path) -> Option<&Handle> {
        self.exe_icons.get(p).and_then(Option::as_ref)
    }

    /// Ícone da janela em cache.
    pub fn win_icon(&self, h: RawHwnd) -> Option<&Handle> {
        self.win_icons.get(&h).and_then(Option::as_ref)
    }

    /// Nome para mostrar: descrição do `.exe`, senão o nome sem `.exe`.
    pub fn label<'a>(&'a self, g: &'a Group) -> &'a str {
        g.exe.as_ref().and_then(|e| self.descs.get(e)).and_then(Option::as_deref).unwrap_or_else(|| strip_exe(&g.name))
    }

    /// Aviso de erro ainda à vista.
    pub fn error_text(&self) -> Option<&str> {
        self.error.as_ref().filter(|(_, t)| t.elapsed() < ERROR_FOR).map(|(e, _)| e.as_str())
    }

    /// Grupo mostrado com o nome `name`.
    pub fn find(&self, name: &str) -> Option<&Group> {
        self.shown.as_ref()?.iter().map(|s| &s.g).find(|g| g.name == name)
    }

    /// Tira o grupo da lista já (a próxima amostra confirma).
    pub fn drop_group(&mut self, name: &str) {
        if let Some(v) = self.shown.as_mut() {
            v.retain(|s| s.g.name != name);
        }
        self.all.retain(|g| g.name != name);
    }

    fn reshow(&mut self) {
        sort(&mut self.all, self.sort);
        let n = &self.proc_needle;
        let shown = self.all.iter().filter(|g| n.is_empty() || matches(&g.name, n) || matches(self.label(g), n)).cloned().map(Shown::new).collect();
        self.shown = Some(shown);
    }

    /// Lê ícones/descrições que faltam para as linhas à vista (um lote por vez).
    fn load_missing(&mut self) -> Task<Msg> {
        if self.loading {
            return Task::none();
        }
        let mut keys: Vec<IconKey> = Vec::new();
        let mut paths: Vec<PathBuf> = Vec::new();
        match self.sub {
            Sub::Services => {}
            Sub::Procs => {
                for e in self.shown.iter().flatten().filter_map(|s| s.g.exe.as_ref()) {
                    if !self.exe_icons.contains_key(e) && keys.len() < BATCH {
                        keys.push(IconKey::Exe(e.clone()));
                    }
                    if !self.descs.contains_key(e) && paths.len() < BATCH {
                        paths.push(e.clone());
                    }
                }
            }
            Sub::Apps => {
                for w in self.apps.iter().flatten() {
                    if !self.win_icons.contains_key(&w.hwnd) && keys.len() < BATCH {
                        keys.push(IconKey::Window(w.hwnd, w.wpid, w.exe.clone()));
                    }
                }
                for e in self.tray.iter().map(|t| &t.exe) {
                    if !self.exe_icons.contains_key(e) && keys.len() < BATCH {
                        keys.push(IconKey::Exe(e.clone()));
                    }
                    if !self.descs.contains_key(e) && paths.len() < BATCH {
                        paths.push(e.clone());
                    }
                }
            }
        }
        if keys.is_empty() && paths.is_empty() {
            return Task::none();
        }
        self.loading = true;
        actions::bg(move || {
            use frog_devland_win::appicon::{exe_icon, window_icon};
            let icons = keys
                .into_iter()
                .map(|k| {
                    let i = match &k {
                        IconKey::Exe(p) => exe_icon(p, ICON_PX),
                        IconKey::Window(h, wpid, exe) => window_icon(*h, *wpid, ICON_PX).or_else(|| exe.as_deref().and_then(|p| exe_icon(p, ICON_PX))),
                    };
                    (k, i)
                })
                .collect();
            let descs = paths
                .into_iter()
                .map(|p| {
                    let d = frog_devland_win::tools::file_description(&p);
                    (p, d)
                })
                .collect();
            Msg::Loaded(icons, descs)
        })
    }

    /// Cache passou do teto: fica só o que está à vista.
    fn trim_cache(&mut self) {
        if self.exe_icons.len() + self.win_icons.len() <= CACHE_MAX && self.descs.len() <= CACHE_MAX {
            return;
        }
        // "À vista" = todos os grupos (não só os que passam na pesquisa: limpar não relê ícones).
        let shown: std::collections::HashSet<&PathBuf> = self.all.iter().filter_map(|g| g.exe.as_ref()).chain(self.tray.iter().map(|t| &t.exe)).collect();
        self.exe_icons.retain(|p, _| shown.contains(&p));
        self.descs.retain(|p, _| shown.contains(&p));
        let apps: Vec<RawHwnd> = self.apps.iter().flatten().map(|w| w.hwnd).collect();
        self.win_icons.retain(|h, _| apps.contains(h));
    }

    /// Menu nativo da janela `w`; claro/escuro pelo `mode` do tema (`system` = o do Windows, lido na thread do menu).
    fn menu(&mut self, w: &AppWindow, mode: &'static str) -> Task<Msg> {
        if self.menu_open {
            return Task::none();
        }
        self.menu_open = true;
        let (h, wpid, uwp) = (w.hwnd, w.wpid, w.uwp);
        let has_exe = w.exe.is_some();
        let killable = w.exe.as_ref().and_then(|e| e.file_name()).is_some_and(|n| !is_critical(&n.to_string_lossy()));
        // Fechar sem escolher, janela que sumiu ou falha da thread voltam como id 0: libera o próximo menu.
        actions::menu(Msg::Picked(h, 0), move || {
            // Estado de agora (a lista pode ter alguns ms).
            let Some((min, max)) = frog_devland_win::apps::state(h, wpid) else { return Msg::Picked(h, 0) };
            let act = |id, label: &str, enabled| Item::Action { id, label: label.to_owned(), enabled };
            let items = [
                act(menu_id::ACTIVATE, t!("Trazer para frente", "Bring to front"), true),
                Item::Separator,
                act(menu_id::MINIMIZE, t!("Minimizar", "Minimize"), !min),
                if max || min { act(menu_id::RESTORE, t!("Restaurar", "Restore"), true) } else { act(menu_id::MAXIMIZE, t!("Maximizar", "Maximize"), true) },
                Item::Separator,
                act(menu_id::NEW, t!("Nova janela", "New window"), has_exe && !uwp),
                act(menu_id::LOCATION, t!("Abrir local do arquivo", "Open file location"), has_exe),
                Item::Separator,
                act(menu_id::CLOSE, t!("Fechar janela", "Close window"), true),
                act(menu_id::KILL, t!("Encerrar processo", "End process"), killable),
            ];
            Msg::Picked(h, frog_devland_win::menu::popup(&items, Some(menu_id::ACTIVATE), menu_dark(mode)).unwrap_or(0))
        })
    }


    /// Menu nativo de um app da bandeja: abrir, abrir local, encerrar (o menu do próprio app na bandeja
    /// não tem API pública).
    fn tray_menu(&mut self, t: &TrayApp, mode: &'static str) -> Task<Msg> {
        if self.menu_open {
            return Task::none();
        }
        self.menu_open = true;
        let pid = t.pid;
        let local = !t.packaged;
        let killable = t.exe.file_name().is_some_and(|n| !is_critical(&n.to_string_lossy()));
        actions::menu(Msg::TrayPicked(pid, 0), move || {
            let act = |id, label: &str, enabled| Item::Action { id, label: label.to_owned(), enabled };
            let items = [
                act(menu_id::NEW, t!("Abrir", "Open"), local),
                act(menu_id::LOCATION, t!("Abrir local do arquivo", "Open file location"), local),
                Item::Separator,
                act(menu_id::KILL, t!("Encerrar processo", "End process"), killable),
            ];
            let id = frog_devland_win::menu::popup(&items, local.then_some(menu_id::NEW), menu_dark(mode)).unwrap_or(0);
            Msg::TrayPicked(pid, id)
        })
    }

    /// Ação escolhida no menu da bandeja (ou clique = abrir).
    fn tray_picked(&self, pid: u32, id: u32) -> Task<Msg> {
        let Some(t) = self.tray.iter().find(|t| t.pid == pid) else { return Task::none() };
        match id {
            // Abrir de novo o `.exe`: apps de instância única (Discord, Steam…) mostram a janela.
            menu_id::NEW if !t.packaged => actions::exe(t.exe.clone(), Vec::new(), "abrir da bandeja"),
            menu_id::LOCATION if !t.packaged => actions::select(t.exe.clone()),
            menu_id::KILL => {
                if let Some(n) = t.exe.file_name().map(|n| n.to_string_lossy().into_owned())
                    && !is_critical(&n)
                {
                    return actions::kill_all(vec![t.pid], n).map(Msg::Killed);
                }
            }
            _ => {}
        }
        Task::none()
    }
    /// Ação escolhida no menu (revalidada no Win32: janela fechada no meio é ignorada).
    fn picked(&self, h: RawHwnd, id: u32) -> Task<Msg> {
        let Some(w) = self.apps.iter().flatten().find(|w| w.hwnd == h) else { return Task::none() };
        let op = |op| actions::window(h, w.wpid, op);
        match id {
            menu_id::ACTIVATE => op(WindowOp::Activate),
            menu_id::MINIMIZE => op(WindowOp::Minimize),
            menu_id::MAXIMIZE => op(WindowOp::Maximize),
            menu_id::RESTORE => op(WindowOp::Restore),
            menu_id::CLOSE => op(WindowOp::Close),
            menu_id::NEW if !w.uwp => {
                if let Some(e) = &w.exe {
                    actions::exe(e.clone(), Vec::new(), "nova janela");
                }
            }
            menu_id::LOCATION => {
                if let Some(e) = &w.exe {
                    actions::select(e.clone());
                }
            }
            menu_id::KILL => {
                if let Some(n) = w.exe.as_ref().and_then(|e| e.file_name()).map(|n| n.to_string_lossy().into_owned())
                    && !is_critical(&n)
                {
                    return actions::kill_all(vec![w.pid], n).map(Msg::Killed);
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// Aplica uma mensagem. `mode` = `theme.mode` (claro/escuro do menu).
    pub fn update(&mut self, msg: Msg, mode: &'static str) -> Task<Msg> {
        match msg {
            Msg::Sub(s) => {
                self.sub = s;
                self.typing = false;
                return Task::batch([self.ensure(), self.load_missing()]);
            }
            Msg::Sort(s) => {
                self.sort = s;
                if self.shown.is_some() {
                    self.reshow();
                }
                return self.load_missing();
            }
            Msg::Sample(v) => {
                self.count = v.len();
                self.all = group(v);
                self.reshow();
                self.trim_cache();
                return self.load_missing();
            }
            Msg::WindowsChanged => return self.relist(),
            Msg::Listed(v, tray) => {
                self.listing = false;
                let again = if std::mem::take(&mut self.again) { self.relist() } else { Task::none() };
                // Nada mudou (título igual, foco trocado): não mexe na lista nem relê ícones.
                if self.tray == tray && self.apps.as_ref().is_some_and(|a| a.len() == v.len() && a.iter().all(|w| v.contains(w))) {
                    return again;
                }
                self.tray = tray;
                self.apps = Some(stable_merge(self.apps.take().unwrap_or_default(), v));
                self.trim_cache();
                return Task::batch([again, self.load_missing()]);
            }
            Msg::Loaded(icons, descs) => {
                self.loading = false;
                for (k, i) in icons {
                    let h = i.map(|i| Handle::from_rgba(i.w, i.h, i.px));
                    match k {
                        IconKey::Exe(p) => {
                            self.exe_icons.insert(p, h);
                        }
                        IconKey::Window(w, ..) => {
                            self.win_icons.insert(w, h);
                        }
                    }
                }
                self.descs.extend(descs);
                // Nomes novos podem passar (ou não) na pesquisa.
                if !self.proc_needle.is_empty() && self.shown.is_some() {
                    self.reshow();
                }
                return self.load_missing();
            }
            Msg::Activate(h) => {
                if let Some(w) = self.apps.iter().flatten().find(|w| w.hwnd == h) {
                    actions::window(h, w.wpid, WindowOp::Activate);
                }
            }
            Msg::Menu(h) => {
                if let Some(w) = self.apps.iter().flatten().find(|w| w.hwnd == h).cloned() {
                    return self.menu(&w, mode);
                }
            }
            Msg::TrayOpen(pid) => return self.tray_picked(pid, menu_id::NEW),
            Msg::TrayMenu(pid) => {
                if let Some(t) = self.tray.iter().find(|t| t.pid == pid).cloned() {
                    return self.tray_menu(&t, mode);
                }
            }
            Msg::TrayPicked(pid, id) => {
                self.menu_open = false;
                return self.tray_picked(pid, id);
            }
            Msg::Picked(h, id) => {
                self.menu_open = false;
                return self.picked(h, id);
            }
            Msg::SearchStart => {
                self.typing = true;
                return iced::widget::operation::focus(iced::widget::Id::new(SEARCH_ID));
            }
            Msg::SearchEnd => self.typing = false,
            Msg::SearchInput(q) => self.set_query(q),
            Msg::SearchClear => self.set_query(String::new()),
            Msg::Services(mut v) => {
                sort_services(&mut v);
                // Em curso até chegar no estado-alvo (Running ao iniciar, Stopped ao parar) ou passar do prazo.
                self.svc_busy.retain(|(n, t, start)| {
                    let target = if *start { SvcState::Running } else { SvcState::Stopped };
                    t.elapsed() < SVC_TIMEOUT && !v.iter().any(|s| &s.name == n && s.state == target)
                });
                self.services = Some(v);
                self.refilter_services();
            }
            Msg::SvcStart(n) => {
                let ok = !self.svc_pending(&n) && self.services.iter().flatten().any(|s| s.name == n && s.state == SvcState::Stopped);
                if ok {
                    return self.service_action(n, true);
                }
            }
            Msg::SvcDone(n, err) => {
                if let Some(e) = err {
                    self.svc_busy.retain(|(x, ..)| *x != n);
                    self.error = Some((e, Instant::now()));
                }
            }
            Msg::Killed(denied) => {
                if denied > 0 {
                    self.error = Some((t!("Sem permissão: roda como administrador", "Access denied: it runs as administrator").to_owned(), Instant::now()));
                }
            }
        }
        Task::none()
    }
}


/// Menu escuro? `mode` do tema; `system` = o do Windows (WinRT: chamar na thread do menu).
fn menu_dark(mode: &str) -> bool {
    match mode {
        "dark" => true,
        "light" => false,
        _ => {
            let _com = frog_devland_win::launch::com_sta();
            frog_devland_win::display::system_theme().is_some_and(|t| t.dark)
        }
    }
}
/// Mantém a ordem das janelas que continuam (a lista não pula a cada troca de foco); novas no fim. Puro.
pub fn stable_merge(old: Vec<AppWindow>, new: Vec<AppWindow>) -> Vec<AppWindow> {
    let mut out: Vec<AppWindow> = old.into_iter().filter_map(|o| new.iter().find(|n| n.hwnd == o.hwnd).cloned()).collect();
    for n in new {
        if !out.iter().any(|o| o.hwnd == n.hwnd) {
            out.push(n);
        }
    }
    out
}

/// `chrome.exe` → `chrome`.
pub fn strip_exe(n: &str) -> &str {
    if n.len() > 4 && n[n.len() - 4..].eq_ignore_ascii_case(".exe") { &n[..n.len() - 4] } else { n }
}

/// Memória como no Gerenciador: "340 MB" / "1,2 GB".
pub fn mem(b: u64) -> String {
    const MB: u64 = 1 << 20;
    if b >= 1 << 30 { crate::gib(b) } else { format!("{} MB", b.div_ceil(MB)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, name: &str, cpu: f32, mem: u64) -> Proc {
        Proc { pid, name: name.into(), exe: None, cpu, mem }
    }

    #[test]
    fn groups_by_exe_name() {
        let g = group(vec![p(1, "chrome.exe", 0.1, 100), p(2, "Chrome.exe", 0.2, 50), p(3, "code.exe", 0.05, 500)]);
        assert_eq!(g.len(), 2);
        let c = g.iter().find(|g| g.name == "chrome.exe").unwrap();
        assert_eq!(c.pids, vec![1, 2]);
        assert!((c.cpu - 0.3).abs() < 1e-6);
        assert_eq!(c.mem, 150);
    }

    #[test]
    fn sorts_and_shows_top() {
        let mut g = group(vec![p(1, "a.exe", 0.5, 10), p(2, "b.exe", 0.1, 900), p(3, "c.exe", 0.0, 0)]);
        sort(&mut g, Sort::Cpu);
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["a.exe", "b.exe", "c.exe"]);
        sort(&mut g, Sort::Mem);
        assert_eq!(g[0].name, "b.exe");
        let mut s = Procs::default();
        let _ = s.update(Msg::Sample((0..40).map(|i| p(i, &format!("p{i}.exe"), 0.0, u64::from(i))).collect()), "dark");
        let shown = s.shown.as_ref().unwrap();
        assert_eq!(shown.len(), 40, "todos, sem limite");
        assert_eq!(s.count, 40);
    }

    #[test]
    fn search_filters_processes_and_services() {
        let mut s = Procs { sub: Sub::Procs, ..Procs::default() };
        let _ = s.update(Msg::Sample(vec![p(1, "chrome.exe", 0.0, 1), p(2, "Code.exe", 0.0, 1), p(3, "chrome.exe", 0.0, 1)]), "dark");
        let _ = s.update(Msg::SearchInput("CHRO".into()), "dark");
        assert_eq!(s.shown.as_ref().unwrap().iter().map(|x| x.g.name.as_str()).collect::<Vec<_>>(), ["chrome.exe"]);
        let _ = s.update(Msg::SearchClear, "dark");
        assert_eq!(s.shown.as_ref().unwrap().len(), 2);
        let svc = |name: &str, display: &str, state| Service { name: name.into(), display: display.into(), state, pid: 0, stoppable: true };
        s.sub = Sub::Services;
        let _ = s.update(Msg::Services(vec![svc("b", "Beta", SvcState::Stopped), svc("a", "Alfa", SvcState::Stopped), svc("z", "Zeta", SvcState::Running)]), "dark");
        let names: Vec<&str> = s.svc_shown.iter().map(|&i| s.services.as_ref().unwrap()[i].name.as_str()).collect();
        assert_eq!(names, ["z", "a", "b"], "em execução primeiro, depois A–Z");
        let _ = s.update(Msg::SearchInput("bet".into()), "dark");
        assert_eq!(s.svc_shown.len(), 1);
        assert_eq!(s.proc_query, "", "cada sub-aba tem a sua pesquisa");
    }

    #[test]
    fn critical_refused() {
        assert!(is_critical("csrss.exe") && is_critical("System") && is_critical("LSASS.EXE") && is_critical("svchost.exe"));
        assert!(!is_critical("notepad.exe"));
    }

    #[test]
    fn merge_keeps_order() {
        let w = |h: RawHwnd| AppWindow { hwnd: h, wpid: 1, pid: 1, title: "t".into(), exe: None, minimized: false, maximized: false, uwp: false };
        let m = stable_merge(vec![w(1), w(2), w(3)], vec![w(3), w(4), w(1)]);
        assert_eq!(m.iter().map(|w| w.hwnd).collect::<Vec<_>>(), [1, 3, 4]);
    }

    #[test]
    fn formats() {
        assert_eq!(strip_exe("chrome.exe"), "chrome");
        assert_eq!(strip_exe("System"), "System");
        assert_eq!(mem(340 * (1 << 20)), "340 MB");
        assert_eq!(mem(1_288_490_189), "1,2 GB");
    }
}
