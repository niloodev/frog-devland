//! Ilha Task Land (`module = "tasks"`): quadros kanban (visual Fluent, como a Dev), tarefa aberta num painel
//! lateral. Sem timer: só reage a eventos.
//! Dono do [`store::Store`] (a UI e o MCP mudam tudo por [`store::Op`]); disco e imagens em `devland-io`.
mod board;
mod drag;
mod io;
pub mod mcp;
mod md;
mod menus;
mod panel;
pub mod store;

use frog_devland_ui::Look;
use iced::widget::{image, text_editor};
use iced::{Element, Subscription, Task};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use store::{Date, Op, Priority, Store};

pub use io::{delete_images, read_png, store_png};

/// Espera depois da última mudança antes de gravar.
const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(400);
/// Quanto tempo um aviso de erro fica na tela.
const ERROR_FOR: std::time::Duration = std::time::Duration::from_secs(5);
/// Segurar para excluir.
const HOLD: std::time::Duration = std::time::Duration::from_millis(900);
/// Ids dos campos de texto (foco).
const ID_INPUT: &str = "tasks-input";
const ID_SEARCH: &str = "tasks-search";
const ID_BODY: &str = "tasks-body";

/// Segundos Unix agora.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Hoje (local).
fn today() -> Date {
    let (y, m, d) = frog_devland_win::system::today();
    Date::new(y, m, d).unwrap_or(Date { y: 1970, m: 1, d: 1 })
}

/// Roda `f` numa thread curta e entrega a mensagem.
fn bg(name: &'static str, f: impl FnOnce() -> Msg + Send + 'static) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        if ok.is_err() {
            return Msg::Error("thread indisponível".into());
        }
        rx.await.unwrap_or(Msg::Error("thread caiu".into()))
    })
}

/// Campo de texto de uma linha em edição (só um por vez; é o que pede o teclado).
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Nome do quadro.
    BoardName(String),
    /// Nova tarefa no fim da coluna.
    NewTask(u64, String),
    /// Nova coluna.
    NewColumn(String),
    /// Nome da coluna.
    ColumnName(u64, String),
    /// Título da tarefa aberta.
    Title(String),
    /// Novo item de checklist.
    NewCheck(String),
    /// Texto de um item.
    Check(u64, String),
    /// Nova etiqueta (cria e marca na tarefa aberta).
    NewLabel(String),
}

impl Edit {
    fn value(&self) -> &str {
        match self {
            Edit::BoardName(s) | Edit::NewTask(_, s) | Edit::NewColumn(s) | Edit::ColumnName(_, s) | Edit::Title(s) | Edit::NewCheck(s) | Edit::Check(_, s) | Edit::NewLabel(s) => s,
        }
    }

    fn set(&mut self, v: String) {
        match self {
            Edit::BoardName(s) | Edit::NewTask(_, s) | Edit::NewColumn(s) | Edit::ColumnName(_, s) | Edit::Title(s) | Edit::NewCheck(s) | Edit::Check(_, s) | Edit::NewLabel(s) => *s = v,
        }
    }
}

/// Filtros do quadro.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    /// Só com alguma destas etiquetas.
    pub labels: Vec<u64>,
    /// Só com estas prioridades.
    pub priorities: Vec<Priority>,
    /// Só atrasadas.
    pub late: bool,
}

impl Filter {
    fn active(&self) -> bool {
        !self.labels.is_empty() || !self.priorities.is_empty() || self.late
    }
}

/// Mensagens.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Store lido do disco (+ aviso, pode gravar).
    Loaded(Box<Store>, Option<String>, bool),
    /// Fim do aviso de erro.
    ErrorExpired,
    /// Hora de gravar (fim da espera).
    SaveDue,
    /// Resultado da gravação.
    Saved(Result<(), String>),
    /// Erro para mostrar (some em alguns segundos).
    Error(String),
    /// Mudança direta.
    Apply(Op),
    /// Começar a editar um campo.
    StartEdit(Edit),
    /// Texto do campo.
    Input(String),
    /// Enter no campo.
    Submit,
    /// Esc / perdeu o teclado: fecha o campo (o título e itens confirmam).
    Escape,
    /// Pesquisa: começar, texto, limpar.
    SearchStart,
    /// Ver [`Msg::SearchStart`].
    SearchInput(String),
    /// Ver [`Msg::SearchStart`].
    SearchClear,
    /// Menu do quadro (troca, novo, renomear, excluir).
    BoardMenu,
    /// Menu de filtro.
    FilterMenu,
    /// Menu da coluna.
    ColumnMenu(u64),
    /// Escolha num menu nativo.
    Picked(Menu, u32),
    /// "+ Nova" no topo: tarefa na 1ª coluna, aberta na hora.
    NewTop,
    /// Arrastar.
    Drag(drag::Msg),
    /// Abrir tarefa (painel lateral).
    Open(u64),
    /// Fechar o painel.
    Back,
    /// Página: menus de propriedade.
    StatusMenu,
    /// Ver [`Msg::StatusMenu`].
    PriorityMenu,
    /// Ver [`Msg::StatusMenu`].
    LabelsMenu,
    /// Abrir/fechar o calendário.
    DueToggle,
    /// Mês do calendário (+/-).
    DueMonth(i32),
    /// Data escolhida (`None` = limpar).
    DuePick(Option<Date>),
    /// Descrição: começar a editar.
    BodyEdit,
    /// Descrição: ação do editor.
    Body(text_editor::Action),
    /// Descrição: concluir.
    BodyDone,
    /// Ctrl+V na descrição: tentar colar imagem.
    PasteImage,
    /// Imagem colada (nome) ou nada.
    Pasted(Result<Option<String>, String>),
    /// Imagem decodificada (`chave`, handle).
    ImageLoaded(String, Option<image::Handle>),
    /// Link clicado na descrição.
    Link(String),
    /// Segurar excluir: começa / solta / quadro.
    HoldStart,
    /// Ver [`Msg::HoldStart`].
    HoldEnd,
    /// Ver [`Msg::HoldStart`].
    Frame,
}

/// Qual menu nativo voltou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// Do quadro.
    Board,
    /// De filtro.
    Filter,
    /// Da coluna.
    Column(u64),
    /// Status (coluna) da tarefa aberta.
    Status,
    /// Prioridade.
    Priority,
    /// Etiquetas.
    Labels,
}

/// O que está na tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Board,
    Task(u64),
}

/// Estado da ilha.
#[derive(Default)]
pub struct Tasks {
    dir: Option<PathBuf>,
    store: Option<Store>,
    loading: bool,
    /// Gravação: espera em curso / algo mudou desde a última / gravando.
    save_wait: bool,
    dirty: bool,
    saving: bool,
    changed_at: Option<std::time::Instant>,
    view: Option<View>,
    edit: Option<Edit>,
    searching: bool,
    query: String,
    filter: Filter,
    drag: drag::Drag,
    /// Descrição em edição.
    body: Option<text_editor::Content>,
    /// Descrição renderizada (parse no `update`, nunca no `view`).
    md: iced::widget::markdown::Content,
    /// Mês do calendário aberto.
    cal: Option<(u16, u8)>,
    /// Imagens decodificadas da tarefa aberta (`img/<n>.png`) e as pedidas.
    images: HashMap<String, image::Handle>,
    pending: HashSet<String>,
    /// Imagens que falharam (não tenta de novo até a descrição mudar).
    failed: HashSet<String>,
    /// `tasks.json` lido (ou ausente): pode gravar por cima.
    writable: bool,
    /// Pesquisa em minúsculas (calculada ao digitar).
    query_lc: String,
    hold: Option<std::time::Instant>,
    error: Option<(String, std::time::Instant)>,
    today: Option<Date>,
    /// Coberta ou tela apagada (sem animação). Começa `false`: a ilha nasce visível.
    hidden: bool,
    width: f32,
    dark: bool,
}

impl Tasks {
    /// Pasta de dados (`<config>\tasks`); lê o store na 1ª vez.
    pub fn configure(&mut self, config_dir: &std::path::Path) -> Task<Msg> {
        let dir = config_dir.join("tasks");
        if self.dir.as_ref() == Some(&dir) {
            return Task::none();
        }
        self.dir = Some(dir.clone());
        self.loading = true;
        bg("devland-io", move || {
            let l = io::load(&dir);
            Msg::Loaded(Box::new(l.store), l.warn, l.writable)
        })
    }

    /// Ilha visível (coberta/tela apagada = sem animação).
    pub fn set_visible(&mut self, v: bool) {
        self.hidden = !v;
    }

    /// Tema escuro (menus nativos).
    pub fn set_dark(&mut self, d: bool) {
        self.dark = d;
    }

    /// Largura da janela (DIPs).
    pub fn set_width(&mut self, w: f32) {
        self.width = w;
    }

    /// Algum campo de texto aberto: a ilha precisa do teclado.
    pub fn keyboard_wanted(&self) -> bool {
        self.edit.is_some() || self.searching || self.body.is_some()
    }

    /// O app tirou o teclado (clique fora): confirma o que dá para confirmar e fecha os campos.
    pub fn keyboard_lost(&mut self) -> Task<Msg> {
        let t = self.commit_edit(false);
        self.searching = false;
        let b = self.finish_body();
        Task::batch([t, b])
    }

    /// Pasta de dados (`<config>\tasks`), depois de `configure`.
    pub fn data_dir(&self) -> Option<&std::path::Path> {
        self.dir.as_deref()
    }

    /// Store (para o MCP ler).
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Tarefa aberta no painel.
    fn open_id(&self) -> Option<u64> {
        match self.view_now() {
            View::Task(id) => Some(id),
            View::Board => None,
        }
    }

    /// Largura do quadro: a ilha inteira, ou o que sobra ao lado do painel.
    fn board_width(&self) -> f32 {
        let w = self.width - 2.0 * frog_devland_ui::WIN_PAD;
        if self.open_id().is_some() { w - board::panel_width(w) - 1.0 } else { w }
    }

    fn view_now(&self) -> View {
        match self.view {
            Some(View::Task(id)) if self.store.as_ref().and_then(|s| s.task(id)).is_some() => View::Task(id),
            _ => View::Board,
        }
    }

    fn today(&self) -> Date {
        self.today.unwrap_or_else(today)
    }

    /// Aplica `op` e agenda a gravação. Erro vira aviso.
    fn apply(&mut self, op: Op) -> (Result<u64, String>, Task<Msg>) {
        let Some(s) = self.store.as_mut() else { return (Err("tarefas ainda carregando".into()), Task::none()) };
        // Imagens só da tarefa excluída (ou das tarefas da coluna/quadro excluídos) saem do disco depois.
        let before = deleted_images(s, &op);
        // Só o que mexe em descrição, quadro aberto ou exclui algo muda capas/imagens.
        let images = matches!(op, Op::UpdateTask { body: Some(_), .. } | Op::CreateTask { body: Some(_), .. } | Op::SetActive { .. } | Op::DeleteBoard { .. } | Op::DeleteColumn { .. } | Op::DeleteTask { .. } | Op::CreateBoard { .. });
        let body_of = match &op {
            Op::UpdateTask { task, body: Some(_), .. } => Some(*task),
            _ => None,
        };
        let r = s.apply(op, now());
        if let Err(e) = &r {
            return (r.clone(), self.fail(e.clone()));
        }
        let mut tasks = vec![self.schedule_save()];
        if images {
            self.failed.clear();
            tasks.push(self.sync_images());
        }
        if !before.is_empty()
            && let (Some(dir), Some(s)) = (self.dir.clone(), self.store.as_ref())
        {
            let still: HashSet<String> = s.boards.iter().flat_map(|b| b.columns.iter()).flat_map(|c| c.tasks.iter()).flat_map(|t| store::image_refs(&t.body)).collect();
            let gone: Vec<String> = before.into_iter().filter(|n| !still.contains(n)).collect();
            if !gone.is_empty() {
                tasks.push(bg("devland-io", move || {
                    io::delete_images(&dir, &gone);
                    Msg::Saved(Ok(()))
                }));
            }
        }
        if let View::Task(id) = self.view_now()
            && body_of == Some(id)
        {
            self.reparse(id);
        }
        (r, Task::batch(tasks))
    }

    /// Mostra um erro e agenda o fim do aviso (some sozinho em 5 s).
    fn fail(&mut self, e: String) -> Task<Msg> {
        self.error = Some((e, std::time::Instant::now()));
        bg("devland-wait", || {
            std::thread::sleep(ERROR_FOR);
            Msg::ErrorExpired
        })
    }

    /// Aplica uma operação vinda de fora (MCP) e devolve o id afetado.
    pub fn apply_external(&mut self, op: Op) -> (Result<u64, String>, Task<Msg>) {
        self.apply(op)
    }

    fn schedule_save(&mut self) -> Task<Msg> {
        self.dirty = true;
        self.changed_at = Some(std::time::Instant::now());
        if self.save_wait || self.saving || !self.writable {
            return Task::none();
        }
        self.save_wait = true;
        wait(SAVE_AFTER)
    }

    fn save_now(&mut self) -> Task<Msg> {
        self.save_wait = false;
        if let Some(t) = self.changed_at
            && t.elapsed() < SAVE_AFTER
        {
            self.save_wait = true;
            return wait(SAVE_AFTER - t.elapsed());
        }
        if !self.dirty || !self.writable {
            return Task::none();
        }
        let (Some(dir), Some(s)) = (self.dir.clone(), self.store.as_ref()) else { return Task::none() };
        // Serializa aqui (CPU, sem I/O): evita clonar o store inteiro; o disco fica em `devland-io`.
        let json = serde_json::to_string(s);
        self.dirty = false;
        self.saving = true;
        bg("devland-io", move || Msg::Saved(json.map_err(|e| e.to_string()).and_then(|j| io::save(&dir, &j))))
    }

    /// Pede as imagens do painel aberto que faltam, uma por vez (sem decodificações em paralelo); solta as
    /// que saíram de vista.
    fn sync_images(&mut self) -> Task<Msg> {
        let (Some(dir), Some(s)) = (self.dir.clone(), self.store.as_ref()) else { return Task::none() };
        // Cartões sem capa (imagem no quadro pesava a rolagem no tiny-skia): só as imagens do painel.
        let mut want: HashSet<String> = HashSet::new();
        if let View::Task(id) = self.view_now()
            && let Some(t) = s.task(id)
        {
            for n in store::image_refs(&t.body) {
                want.insert(format!("img/{n}"));
            }
        }
        self.images.retain(|k, _| want.contains(k));
        self.pending.retain(|k| want.contains(k));
        if !self.pending.is_empty() {
            return Task::none();
        }
        let Some(key) = want.into_iter().find(|k| !self.images.contains_key(k) && !self.failed.contains(k)) else { return Task::none() };
        self.pending.insert(key.clone());
        bg("devland-io", move || {
            let h = match key.split_once('/') {
                Some((_, n)) => io::load_rgba(&dir, n),
                None => None,
            }
            .map(|(w, h, px)| image::Handle::from_rgba(w, h, px));
            Msg::ImageLoaded(key, h)
        })
    }

    /// Refaz o Markdown renderizado da tarefa `id`.
    fn reparse(&mut self, id: u64) {
        if let Some(t) = self.store.as_ref().and_then(|s| s.task(id)) {
            self.md = iced::widget::markdown::Content::parse(&t.body);
        }
    }

    /// Fecha o campo aberto; `submit` = Enter (cria/confirma). Título e itens confirmam também ao sair.
    fn commit_edit(&mut self, submit: bool) -> Task<Msg> {
        let Some(e) = self.edit.take() else { return Task::none() };
        let v = e.value().trim().to_owned();
        let board = self.store.as_ref().and_then(Store::active_board).map(|b| b.id);
        let open = match self.view_now() {
            View::Task(id) => Some(id),
            View::Board => None,
        };
        let op = match e {
            Edit::BoardName(_) if !v.is_empty() => board.map(|b| Op::UpdateBoard { board: b, name: Some(v), emoji: None }),
            Edit::ColumnName(c, _) if !v.is_empty() => Some(Op::UpdateColumn { column: c, name: Some(v), tone: None }),
            Edit::Title(_) if !v.is_empty() => open.map(|t| Op::UpdateTask { task: t, title: Some(v), body: None, labels: None, priority: None, due: None }),
            Edit::Check(c, _) if !v.is_empty() => open.map(|t| Op::UpdateCheck { task: t, check: c, text: Some(v), done: None }),
            Edit::NewTask(c, _) if submit && !v.is_empty() => {
                let (_, t) = self.apply(Op::CreateTask { column: c, title: v, body: None, index: None, labels: None, priority: None, due: None });
                // Enter cria e já abre outro campo na mesma coluna (como no Notion).
                self.edit = Some(Edit::NewTask(c, String::new()));
                return Task::batch([t, focus(ID_INPUT)]);
            }
            Edit::NewColumn(_) if submit && !v.is_empty() => board.map(|b| Op::CreateColumn { board: b, name: v, tone: None, index: None }),
            Edit::NewCheck(_) if submit && !v.is_empty() => {
                let Some(t) = open else { return Task::none() };
                let (_, task) = self.apply(Op::AddCheck { task: t, text: v });
                self.edit = Some(Edit::NewCheck(String::new()));
                return Task::batch([task, focus(ID_INPUT)]);
            }
            Edit::NewLabel(_) if submit && !v.is_empty() => {
                let (Some(b), Some(t)) = (board, open) else { return Task::none() };
                let n = self.store.as_ref().and_then(Store::active_board).map_or(0, |b| b.labels.len());
                let tone = store::Tone::ALL[(n + 1) % store::Tone::ALL.len()];
                let (r, t1) = self.apply(Op::CreateLabel { board: b, name: v, tone: Some(tone) });
                let t2 = match r {
                    Ok(l) if !self.task_has_label(t, l) => self.apply(Op::ToggleLabel { task: t, label: l }).1,
                    _ => Task::none(),
                };
                return Task::batch([t1, t2]);
            }
            _ => None,
        };
        match op {
            Some(op) => self.apply(op).1,
            None => Task::none(),
        }
    }

    fn task_has_label(&self, task: u64, label: u64) -> bool {
        self.store.as_ref().and_then(|s| s.task(task)).is_some_and(|t| t.labels.contains(&label))
    }

    /// Fecha o editor da descrição gravando o texto.
    fn finish_body(&mut self) -> Task<Msg> {
        let Some(c) = self.body.take() else { return Task::none() };
        let View::Task(id) = self.view_now() else { return Task::none() };
        let text = c.text();
        // O editor termina com "\n" a mais; sem mudança, não grava.
        let text = text.strip_suffix('\n').unwrap_or(&text).to_owned();
        if self.store.as_ref().and_then(|s| s.task(id)).is_some_and(|t| t.body == text) {
            return Task::none();
        }
        self.apply(Op::UpdateTask { task: id, title: None, body: Some(text), labels: None, priority: None, due: None }).1
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        match m {
            Msg::Loaded(s, warn, writable) => {
                self.writable = writable;
                self.loading = false;
                // Mudanças feitas antes de ler (impossível pela UI; MCP espera o carregamento) não se perdem: só substitui se vazio.
                if self.store.is_none() {
                    self.store = Some(*s);
                }
                self.today = Some(today());
                let t = self.sync_images();
                return match warn {
                    Some(w) => Task::batch([t, self.fail(w)]),
                    None => t,
                };
            }
            Msg::SaveDue => return self.save_now(),
            Msg::Saved(r) => {
                self.saving = false;
                if let Err(e) = r {
                    self.dirty = true;
                    return self.fail(format!("gravar tarefas: {e}"));
                }
                if self.dirty && !self.save_wait {
                    self.save_wait = true;
                    return wait(SAVE_AFTER);
                }
            }
            Msg::Error(e) => return self.fail(e),
            Msg::ErrorExpired => {
                if self.error.as_ref().is_some_and(|(_, at)| at.elapsed() >= ERROR_FOR) {
                    self.error = None;
                }
            }
            Msg::Apply(op) => return self.apply(op).1,
            Msg::StartEdit(e) => {
                let t = self.commit_edit(false);
                let b = self.finish_body();
                self.edit = Some(e);
                return Task::batch([t, b, focus(ID_INPUT), select_all(ID_INPUT)]);
            }
            Msg::Input(v) => {
                if let Some(e) = self.edit.as_mut() {
                    e.set(v.chars().take(store::limits::TITLE).collect());
                }
            }
            Msg::Submit => return self.commit_edit(true),
            Msg::Escape => {
                if self.drag.active() {
                    self.drag = drag::Drag::default();
                    return Task::none();
                }
                if self.cal.take().is_some() {
                    return Task::none();
                }
                // Campos de "novo" fecham sem criar; edição de algo existente confirma (como clicar fora).
                if matches!(self.edit, Some(Edit::NewTask(..) | Edit::NewColumn(_) | Edit::NewCheck(_) | Edit::NewLabel(_))) {
                    self.edit = None;
                    return Task::none();
                }
                if self.edit.is_some() {
                    return self.commit_edit(false);
                }
                if self.body.is_some() {
                    return self.finish_body();
                }
                if self.searching {
                    self.searching = false;
                    return Task::none();
                }
                if self.view_now() != View::Board {
                    return self.update(Msg::Back);
                }
            }
            Msg::SearchStart => {
                let t = self.commit_edit(false);
                self.searching = true;
                return Task::batch([t, focus(ID_SEARCH)]);
            }
            Msg::SearchInput(q) => {
                self.query = q.chars().take(100).collect();
                self.query_lc = self.query.trim().to_lowercase();
            }
            Msg::SearchClear => {
                self.query.clear();
                self.query_lc.clear();
                self.searching = false;
            }
            Msg::BoardMenu => return self.board_menu(),
            Msg::FilterMenu => return self.filter_menu(),
            Msg::ColumnMenu(c) => return self.column_menu(c),
            Msg::Picked(menu, id) => return self.picked(menu, id),
            Msg::NewTop => {
                let Some(col) = self.store.as_ref().and_then(Store::active_board).and_then(|b| b.columns.first()).map(|c| c.id) else { return Task::none() };
                let (r, t) = self.apply(Op::CreateTask { column: col, title: "Sem título".into(), body: None, index: Some(0), labels: None, priority: None, due: None });
                if let Ok(id) = r {
                    let o = self.update(Msg::Open(id));
                    self.edit = Some(Edit::Title(String::new()));
                    return Task::batch([t, o, focus(ID_INPUT)]);
                }
                return t;
            }
            Msg::Drag(d) => return self.drag_msg(d),
            Msg::Open(id) => {
                let t = self.commit_edit(false);
                self.view = Some(View::Task(id));
                self.cal = None;
                self.hold = None;
                self.reparse(id);
                return Task::batch([t, self.sync_images()]);
            }
            Msg::Back => {
                let t = self.commit_edit(false);
                let b = self.finish_body();
                self.view = Some(View::Board);
                self.cal = None;
                self.hold = None;
                self.md = iced::widget::markdown::Content::default();
                return Task::batch([t, b, self.sync_images()]);
            }
            Msg::StatusMenu => return self.page_menu(Menu::Status),
            Msg::PriorityMenu => return self.page_menu(Menu::Priority),
            Msg::LabelsMenu => return self.page_menu(Menu::Labels),
            Msg::DueToggle => {
                let t = self.today();
                let due = self.open_task().and_then(|x| x.due).unwrap_or(t);
                self.cal = if self.cal.is_some() { None } else { Some((due.y, due.m)) };
            }
            Msg::DueMonth(d) => {
                if let Some((y, m)) = self.cal.as_mut() {
                    let idx = i32::from(*y) * 12 + i32::from(*m) - 1 + d;
                    *y = (idx.div_euclid(12)).clamp(1970, 9999) as u16;
                    *m = (idx.rem_euclid(12) + 1) as u8;
                }
            }
            Msg::DuePick(d) => {
                self.cal = None;
                if let View::Task(id) = self.view_now() {
                    return self.apply(Op::UpdateTask { task: id, title: None, body: None, labels: None, priority: None, due: Some(d) }).1;
                }
            }
            Msg::BodyEdit => {
                let t = self.commit_edit(false);
                let text = self.open_task().map(|x| x.body.clone()).unwrap_or_default();
                let mut c = text_editor::Content::with_text(&text);
                c.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                self.body = Some(c);
                return Task::batch([t, focus(ID_BODY)]);
            }
            Msg::Body(a) => {
                if let Some(c) = self.body.as_mut() {
                    // Teto da descrição: não deixa crescer além (colar algo enorme é ignorado).
                    let big = matches!(&a, text_editor::Action::Edit(text_editor::Edit::Paste(p)) if p.len() + c.text().len() > store::limits::BODY);
                    if !big {
                        c.perform(a);
                    }
                }
            }
            Msg::BodyDone => return self.finish_body(),
            Msg::PasteImage => {
                let Some(dir) = self.dir.clone() else { return Task::none() };
                if self.body.is_none() || !frog_devland_win::clipboard::has_image() {
                    return Task::none();
                }
                return bg("devland-io", move || Msg::Pasted(io::paste(&dir)));
            }
            Msg::Pasted(Ok(Some(name))) => {
                if let Some(c) = self.body.as_mut() {
                    let snippet = format!("\n![](img/{name})\n");
                    c.perform(text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(snippet))));
                }
            }
            Msg::Pasted(Ok(None)) => {}
            Msg::Pasted(Err(e)) => return self.fail(format!("colar imagem: {e}")),
            Msg::ImageLoaded(k, h) => {
                if self.pending.remove(&k) {
                    match h {
                        Some(h) => {
                            self.images.insert(k, h);
                        }
                        None => {
                            self.failed.insert(k);
                        }
                    }
                }
                // Uma por vez: pede a próxima.
                return self.sync_images();
            }
            Msg::Link(url) => {
                // Só http(s): abre no navegador padrão (sem shell).
                if frog_devland_win::launch::web_url_ok(&url) {
                    std::thread::Builder::new()
                        .name("devland-launch".into())
                        .stack_size(256 * 1024)
                        .spawn(move || {
                            let _com = frog_devland_win::launch::com_sta();
                            let _ = frog_devland_win::launch::launch(&frog_devland_win::launch::Target::Web(url));
                        })
                        .ok();
                }
            }
            Msg::HoldStart => self.hold = Some(std::time::Instant::now()),
            Msg::HoldEnd => self.hold = None,
            Msg::Frame => {
                if let Some(t) = self.hold
                    && t.elapsed() >= HOLD
                {
                    self.hold = None;
                    if let View::Task(id) = self.view_now() {
                        let b = self.update(Msg::Back);
                        return Task::batch([self.apply(Op::DeleteTask { task: id }).1, b]);
                    }
                }
            }
        }
        Task::none()
    }

    fn open_task(&self) -> Option<&store::Task> {
        match self.view_now() {
            View::Task(id) => self.store.as_ref()?.task(id),
            View::Board => None,
        }
    }

    /// Assinaturas: teclas (Esc, Ctrl+V) com teclado ligado, mouse durante o arrasto, quadros no segurar.
    pub fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            if self.keyboard_wanted() || self.drag.active() { iced::event::listen_with(keys) } else { Subscription::none() },
            if self.drag.active() || (self.drag.pressed() && self.filtering()) { iced::event::listen_with(drag::release).map(Msg::Drag) } else if self.drag.pressed() { iced::event::listen_with(drag::mouse).map(Msg::Drag) } else { Subscription::none() },
            if self.hold.is_some() && !self.hidden { iced::window::frames().map(|_| Msg::Frame) } else { Subscription::none() },
        ])
    }

    /// A ilha.
    pub fn view<'a>(&'a self, l: &Look) -> Element<'a, Msg> {
        let Some(s) = self.store.as_ref() else { return board::loading(l) };
        let Some(b) = s.active_board() else { return board::loading(l) };
        let w = self.width - 2.0 * frog_devland_ui::WIN_PAD;
        let content: Element<'a, Msg> = match self.open_id() {
            Some(id) => {
                let pw = board::panel_width(w);
                iced::widget::Row::new().push(board::view(self, l, s, w - pw - 1.0)).push(panel::view(self, l, s, id, pw)).into()
            }
            None => board::view(self, l, s, w),
        };
        board::overlay(self, l, b, content)
    }
}

/// Teclas com o teclado ligado: Esc fecha; Ctrl+V tenta colar imagem (o editor cola o texto sozinho).
fn keys(e: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    use iced::keyboard::{Event as K, Key, key::Named};
    match e {
        iced::Event::Keyboard(K::KeyPressed { key: Key::Named(Named::Escape), .. }) => Some(Msg::Escape),
        iced::Event::Keyboard(K::KeyPressed { key: Key::Character(c), modifiers, .. }) if modifiers.command() && c.as_str().eq_ignore_ascii_case("v") => Some(Msg::PasteImage),
        _ => None,
    }
}

/// Foca o campo `id`.
fn focus(id: &'static str) -> Task<Msg> {
    iced::widget::operation::focus(iced::widget::Id::new(id))
}

fn select_all(id: &'static str) -> Task<Msg> {
    iced::widget::operation::select_all(iced::widget::Id::new(id))
}

/// `Msg::SaveDue` depois de `d` (uma thread curta que só dorme; sem timer periódico).
fn wait(d: std::time::Duration) -> Task<Msg> {
    bg("devland-wait", move || {
        std::thread::sleep(d);
        Msg::SaveDue
    })
}

/// Imagens citadas pelo que `op` vai apagar (tarefa, coluna ou quadro).
fn deleted_images(s: &Store, op: &Op) -> Vec<String> {
    let tasks: Vec<&store::Task> = match op {
        Op::DeleteTask { task } => s.task(*task).into_iter().collect(),
        Op::DeleteColumn { column } => s.column_pos(*column).map(|(b, c)| s.boards[b].columns[c].tasks.iter().collect()).unwrap_or_default(),
        Op::DeleteBoard { board } => s.board_index(*board).map(|b| s.boards[b].columns.iter().flat_map(|c| c.tasks.iter()).collect()).unwrap_or_default(),
        Op::UpdateTask { task, body: Some(_), .. } => s.task(*task).into_iter().collect(),
        _ => Vec::new(),
    };
    tasks.iter().flat_map(|t| store::image_refs(&t.body)).collect()
}

impl Tasks {
    /// Depuração (`debug-shot`), pelo passo `n`: quadro, painel da 1ª tarefa, "Nova tarefa" aberta, arrasto parado.
    pub fn debug_open(&mut self, n: usize) -> Task<Msg> {
        let first = self.store.as_ref().and_then(Store::active_board).and_then(|b| b.columns.iter().flat_map(|c| c.tasks.iter()).next()).map(|t| t.id);
        let col = self.store.as_ref().and_then(Store::active_board).and_then(|b| b.columns.first()).map(|c| c.id);
        // Cada passo começa sem arrasto (o simulado do passo 3 não fica pendurado).
        self.drag = drag::Drag::default();
        // Passo 3: arrasto simulado (de preferência um cartão com capa) parado sobre a 2ª coluna.
        if n % 4 == 3 {
            let b = self.store.as_ref().and_then(Store::active_board);
            let pick = b.and_then(|b| b.columns.iter().flat_map(|c| c.tasks.iter()).find(|t| t.body.contains("![](")).or_else(|| b.columns.iter().flat_map(|c| c.tasks.iter()).next())).map(|t| t.id);
            let col2 = b.and_then(|b| b.columns.get(1)).map(|c| c.id);
            if let (Some(id), Some(c2)) = (pick, col2) {
                let _ = self.update(Msg::Back);
                let _ = self.drag_msg(drag::Msg::Press(drag::Grab::Task(id)));
                let _ = self.drag_msg(drag::Msg::Cursor(iced::Point::new(100.0, 200.0)));
                let _ = self.drag_msg(drag::Msg::Cursor(iced::Point::new(520.0, 260.0)));
                let _ = self.drag_msg(drag::Msg::Over(drag::Target::Task { col: c2, index: 1 }));
            }
            return Task::none();
        }
        match (n % 4, first, col) {
            (1, Some(id), _) => self.update(Msg::Open(id)),
            (2, _, Some(c)) => {
                let back = self.update(Msg::Back);
                Task::batch([back, self.update(Msg::StartEdit(Edit::NewTask(c, "Revisar layout".into())))])
            }
            _ => self.update(Msg::Back),
        }
    }
}
