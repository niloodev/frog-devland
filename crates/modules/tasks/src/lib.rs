//! Ilha Task Land (`module = "tasks"`): quadros kanban (visual Fluent, como a Dev), tarefa aberta num painel
//! lateral. Sem timer: só reage a eventos.
//! Dono do [`store::Store`] (a UI e o MCP mudam tudo por [`store::Op`]); disco e imagens em `devland-io`.
pub mod archive;
mod board;
mod drag;
mod io;
pub mod mcp;
mod md;
mod menus;
mod panel;
pub mod store;

use frog_devland_i18n::{fmt, t};
use frog_devland_ui::Look;
use iced::widget::{image, text_editor};
use iced::{Element, Subscription, Task};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use store::{Date, Op, Priority, Store};

pub use io::{archive_dir, delete_images, read_png, store_png, write_archive};

/// Espera depois da última mudança antes de gravar.
const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(400);
/// Quanto tempo um aviso (erro ou sucesso) fica na tela.
pub(crate) const TOAST_FOR: std::time::Duration = std::time::Duration::from_secs(5);
// A chave fica "Copiada" o mesmo tempo do "Copiado" da Dev.
use frog_devland_ui::COPIED_FOR;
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

/// Dia local (fuso e horário de verão do Windows) de um instante Unix; sem conversão, o dia em UTC.
pub(crate) fn local_date(secs: u64) -> Date {
    frog_devland_win::system::local_time(secs as i64).and_then(|t| Date::new(t.year, t.month, t.day)).unwrap_or_else(|| Date::from_days((secs / 86_400) as i64))
}

/// Roda `f` numa thread curta e entrega a mensagem.
fn bg(name: &'static str, f: impl FnOnce() -> Msg + Send + 'static) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || {
            let _ = tx.send(f());
        });
        if ok.is_err() {
            return Msg::Error(t!("thread indisponível", "thread unavailable").into());
        }
        rx.await.unwrap_or(Msg::Error(t!("thread caiu", "thread crashed").into()))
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

    /// Máximo de caracteres (os limites do store: passar deles perderia o texto ao gravar).
    fn max(&self) -> usize {
        match self {
            Edit::BoardName(_) | Edit::NewColumn(_) | Edit::ColumnName(..) | Edit::NewLabel(_) => store::limits::NAME,
            Edit::NewTask(..) | Edit::Title(_) => store::limits::TITLE,
            Edit::NewCheck(_) | Edit::Check(..) => store::limits::CHECK,
        }
    }

    fn set(&mut self, v: String) {
        match self {
            Edit::BoardName(s) | Edit::NewTask(_, s) | Edit::NewColumn(s) | Edit::ColumnName(_, s) | Edit::Title(s) | Edit::NewCheck(s) | Edit::Check(_, s) | Edit::NewLabel(s) => *s = v,
        }
    }
}

/// Título de uma tarefa criada antes de alguém escrever (no idioma de agora).
fn untitled() -> &'static str {
    t!("Sem título", "Untitled")
}

/// Título de rascunho em qualquer idioma (o idioma pode ter mudado com a tarefa aberta).
fn is_untitled(s: &str) -> bool {
    s == "Sem título" || s == "Untitled"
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
    /// Um aviso (erro ou sucesso) pode ter vencido: tira os vencidos. Também é o retorno de tarefas de fundo
    /// que não têm o que contar (apagar um `.md` órfão).
    Expired,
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
    /// Esc: cancela o arrasto ou fecha o campo sem gravar (só a descrição grava), a pesquisa ou o painel.
    Escape,
    /// Limpar a pesquisa e os filtros.
    ClearAll,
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
    /// Arquivar tarefas concluídas: grava os `.md` (fora da UI) e só então tira do quadro.
    Archive(Vec<u64>),
    /// Ver [`Msg::Archive`]: o arquivo gravado (ou o erro) de cada tarefa.
    Archived(Vec<(u64, Result<PathBuf, String>)>),
    /// Abrir a pasta das arquivadas no Explorer (criada se faltar).
    OpenArchive,
    /// Ver [`Msg::OpenArchive`]: falhou (pasta sem permissão, Explorer) = aviso.
    OpenedArchive(Result<(), String>),
    /// Copiar a chave (`F-12`) da tarefa `id`; ela fica "Copiada" por um instante.
    CopyKey(u64),
    /// Fim do "Copiada".
    CopiedExpired,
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
    /// Do quadro (o que estava aberto ao abrir o menu).
    Board(u64),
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

/// Descrição em edição: a tarefa, o texto do editor ao abrir e a descrição gravada naquele momento.
#[derive(Debug, Clone, Default)]
struct BodyOf {
    task: u64,
    start: String,
    saved: String,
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
    /// Valor do campo ao abrir: igual ao fechar = nada a gravar (o MCP pode ter mudado nesse meio-tempo).
    edit_from: String,
    /// Criada pelo "Nova tarefa" do topo e ainda aberta: some ao fechar se continuar intocada.
    draft: Option<u64>,
    searching: bool,
    query: String,
    filter: Filter,
    drag: drag::Drag,
    /// Descrição em edição.
    body: Option<text_editor::Content>,
    /// De quem é a descrição em edição.
    body_of: BodyOf,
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
    /// Aviso de sucesso (arquivou), com "Abrir arquivadas"; some como o de erro, que tem a vez se houver os dois.
    notice: Option<(String, std::time::Instant)>,
    /// Chave copiada há pouco (tarefa, quando): o painel mostra "Copiada".
    copied: Option<(u64, std::time::Instant)>,
    /// Tarefas com o `.md` sendo gravado (entre `Msg::Archive` e `Msg::Archived`).
    archiving: HashSet<u64>,
    today: Option<Date>,
    /// Coberta ou tela apagada (sem animação). Começa `false`: a ilha nasce visível.
    hidden: bool,
    width: f32,
    dark: bool,
    /// Dados fixos das capturas (`fixture`): o quadro é montado uma vez e a leitura do disco é ignorada.
    fixed: bool,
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
        // Trocar de quadro fecha o painel antes (grava campos e descrição no quadro certo); vale para o MCP.
        let leaves = match &op {
            Op::CreateBoard { .. } | Op::DeleteBoard { .. } => true,
            Op::SetActive { board } => self.store.as_ref().and_then(Store::active_board).is_some_and(|b| b.id != *board),
            _ => false,
        };
        let back = if leaves && self.store.is_some() { self.update(Msg::Back) } else { Task::none() };
        let Some(s) = self.store.as_mut() else { return (Err(t!("tarefas ainda carregando", "tasks still loading").into()), Task::none()) };
        // Imagens só da tarefa excluída (ou das tarefas da coluna/quadro excluídos) saem do disco depois.
        let before = deleted_images(s, &op);
        // Só o que mexe em descrição, quadro aberto ou exclui algo muda capas/imagens.
        let images = matches!(op, Op::UpdateTask { body: Some(_), .. } | Op::CreateTask { body: Some(_), .. } | Op::SetActive { .. } | Op::DeleteBoard { .. } | Op::DeleteColumn { .. } | Op::DeleteTask { .. } | Op::ArchiveTask { .. } | Op::CreateBoard { .. });
        let body_of = match &op {
            Op::UpdateTask { task, body: Some(_), .. } => Some(*task),
            _ => None,
        };
        let r = s.apply(op, now());
        if let Err(e) = &r {
            return (r.clone(), Task::batch([back, self.fail(e.clone())]));
        }
        let mut tasks = vec![back, self.schedule_save()];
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
            std::thread::sleep(TOAST_FOR);
            Msg::Expired
        })
    }

    /// Mostra um aviso de sucesso (com "Abrir arquivadas") e agenda o fim dele (o mesmo tempo do erro).
    fn notify(&mut self, s: String) -> Task<Msg> {
        self.notice = Some((s, std::time::Instant::now()));
        bg("devland-wait", || {
            std::thread::sleep(TOAST_FOR);
            Msg::Expired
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

    /// O app vai fechar: fecha os campos abertos e devolve a gravação do que falta (disco: rodar fora da UI).
    pub fn last_save(&mut self) -> Option<impl FnOnce() -> Result<(), String> + Send + 'static> {
        let _ = self.keyboard_lost();
        if !(self.dirty || self.saving) || !self.writable {
            return None;
        }
        let (dir, json) = (self.dir.clone()?, serde_json::to_string(self.store.as_ref()?).map_err(|e| e.to_string()));
        self.dirty = false;
        Some(move || io::save(&dir, &json?))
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

    /// Arquiva `ids` (só as de colunas de concluídas): fecha campo e descrição abertos (o arquivo leva a última
    /// versão), monta os `.md` aqui e grava em `devland-io`; a tarefa só sai do quadro em `Msg::Archived`.
    fn archive(&mut self, ids: Vec<u64>) -> Task<Msg> {
        let pre = Task::batch([self.commit_edit(false), self.finish_body()]);
        if self.fixed {
            return pre;
        }
        // Só leitura: o `.md` seria gravado e a tarefa voltaria ao reabrir (e um 2º arquivar faria um "(2)").
        if !self.writable {
            return Task::batch([pre, self.fail(t!("Tarefas em modo só leitura: nada foi arquivado", "Tasks are read-only: nothing was archived").into())]);
        }
        // Clique duplo (ou a coluna inteira com uma já a caminho): cada tarefa vai uma vez só.
        let ids: Vec<u64> = ids.into_iter().filter(|id| !self.archiving.contains(id)).collect();
        let (Some(dir), Some(s)) = (self.dir.clone(), self.store.as_ref()) else { return pre };
        let today = self.today();
        let (files, errs): (Vec<_>, Vec<_>) = ids.into_iter().map(|id| archive::render(s, id, today, local_date)).partition(Result::is_ok);
        let files: Vec<archive::Archived> = files.into_iter().filter_map(Result::ok).collect();
        let warn = match errs.into_iter().find_map(Result::err) {
            Some(e) => self.fail(e),
            None => Task::none(),
        };
        if files.is_empty() {
            return Task::batch([pre, warn]);
        }
        self.archiving.extend(files.iter().map(|a| a.id));
        let write = bg("devland-io", move || {
            let r = io::write_archive(&dir, &files);
            Msg::Archived(files.iter().map(|a| a.id).zip(r).collect())
        });
        Task::batch([pre, warn, write])
    }

    /// Refaz o Markdown renderizado da tarefa `id`.
    fn reparse(&mut self, id: u64) {
        if let Some(t) = self.store.as_ref().and_then(|s| s.task(id)) {
            self.md = iced::widget::markdown::Content::parse(&t.body);
        }
    }

    /// A tarefa do "Nova tarefa" do topo fechou: apaga se ninguém escreveu nem mudou nada nela.
    fn drop_draft(&mut self) -> Task<Msg> {
        let Some(id) = self.draft.take() else { return Task::none() };
        let blank = self.store.as_ref().is_some_and(|s| {
            s.task_pos(id).is_some_and(|(_, c, _)| c == 0)
                && s.task(id).is_some_and(|t| is_untitled(&t.title) && t.body.trim().is_empty() && t.labels.is_empty() && t.priority.is_none() && t.due.is_none() && t.checklist.is_empty())
        });
        if blank { self.apply(Op::DeleteTask { task: id }).1 } else { Task::none() }
    }

    /// Fecha o campo aberto gravando o que há nele (Esc descarta, em `update`);
    /// `submit` = Enter: nos de tarefa e item, reabre outro.
    fn commit_edit(&mut self, submit: bool) -> Task<Msg> {
        let Some(e) = self.edit.take() else { return Task::none() };
        let v = e.value().trim().to_owned();
        if matches!(e, Edit::BoardName(_) | Edit::ColumnName(..) | Edit::Title(_) | Edit::Check(..)) && v == self.edit_from.trim() {
            return Task::none();
        }
        let board = self.store.as_ref().and_then(Store::active_board).map(|b| b.id);
        let open = match self.view_now() {
            View::Task(id) => Some(id),
            View::Board => None,
        };
        let op = match e {
            Edit::BoardName(_) if !v.is_empty() => board.map(|b| Op::UpdateBoard { board: b, name: Some(v), emoji: None }),
            Edit::ColumnName(c, _) if !v.is_empty() => Some(Op::UpdateColumn { column: c, name: Some(v), tone: None, done: None }),
            Edit::Title(_) if !v.is_empty() => open.map(|t| Op::UpdateTask { task: t, title: Some(v), body: None, labels: None, priority: None, due: None }),
            Edit::Check(c, _) if !v.is_empty() => open.map(|t| Op::UpdateCheck { task: t, check: c, text: Some(v), done: None }),
            Edit::NewTask(c, _) if !v.is_empty() => {
                let (_, t) = self.apply(Op::CreateTask { column: c, title: v, body: None, index: None, labels: None, priority: None, due: None });
                if !submit {
                    return t;
                }
                // Enter cria e já abre outro campo na mesma coluna (como no Notion).
                self.edit = Some(Edit::NewTask(c, String::new()));
                return Task::batch([t, focus(ID_INPUT)]);
            }
            Edit::NewColumn(_) if !v.is_empty() => board.map(|b| Op::CreateColumn { board: b, name: v, tone: None, index: None }),
            Edit::NewCheck(_) if !v.is_empty() => {
                let Some(t) = open else { return Task::none() };
                let (_, task) = self.apply(Op::AddCheck { task: t, text: v });
                if !submit {
                    return task;
                }
                self.edit = Some(Edit::NewCheck(String::new()));
                return Task::batch([task, focus(ID_INPUT)]);
            }
            Edit::NewLabel(_) if !v.is_empty() => {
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
        let BodyOf { task: id, start, saved } = std::mem::take(&mut self.body_of);
        let text = editor_text(&c);
        let Some(now) = self.store.as_ref().and_then(|s| s.task(id)).map(|t| t.body.clone()) else { return Task::none() };
        // Sem mudança no editor, não grava (nem desfaz o que o MCP mudou enquanto ele estava aberto).
        if text == start || text == now {
            return Task::none();
        }
        let (text, warn) = merge_body(text, &saved, &now);
        let (r, t) = self.apply(Op::UpdateTask { task: id, title: None, body: Some(text), labels: None, priority: None, due: None });
        if warn && r.is_ok() {
            return Task::batch([t, self.fail(t!("A descrição mudou enquanto você editava: as duas versões ficaram", "The description changed while you were editing: both versions were kept").into())]);
        }
        t
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        match m {
            Msg::Loaded(..) if self.fixed => {}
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
                    return self.fail(fmt(t!("gravar tarefas: {}", "saving tasks: {}"), &[&e]));
                }
                if self.dirty && !self.save_wait {
                    self.save_wait = true;
                    return wait(SAVE_AFTER);
                }
            }
            Msg::Error(e) => return self.fail(e),
            Msg::Expired => {
                if self.error.as_ref().is_some_and(|(_, at)| at.elapsed() >= TOAST_FOR) {
                    self.error = None;
                }
                if self.notice.as_ref().is_some_and(|(_, at)| at.elapsed() >= TOAST_FOR) {
                    self.notice = None;
                }
            }
            Msg::Apply(op) => return self.apply(op).1,
            Msg::StartEdit(e) => {
                let t = self.commit_edit(false);
                let b = self.finish_body();
                self.edit_from = e.value().to_owned();
                self.edit = Some(e);
                return Task::batch([t, b, focus(ID_INPUT), select_all(ID_INPUT)]);
            }
            Msg::Input(v) => {
                if let Some(e) = self.edit.as_mut() {
                    let max = e.max();
                    e.set(v.chars().take(max).collect());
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
                // Desistiu da tarefa nova sem escrever nada: fecha o painel (e a tarefa some).
                if self.draft.is_some() && self.draft == self.open_id() && matches!(&self.edit, Some(Edit::Title(v)) if v.trim().is_empty()) {
                    return self.update(Msg::Back);
                }
                // Campo de uma linha: fecha sem criar nem mudar (Enter ou clicar fora é que gravam).
                if self.edit.take().is_some() {
                    return Task::none();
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
            Msg::ClearAll => {
                self.filter = Filter::default();
                return self.update(Msg::SearchClear);
            }
            Msg::BoardMenu => return self.board_menu(),
            Msg::FilterMenu => return self.filter_menu(),
            Msg::ColumnMenu(c) => return self.column_menu(c),
            Msg::Picked(menu, id) => return self.picked(menu, id),
            Msg::NewTop => {
                let Some(col) = self.store.as_ref().and_then(Store::active_board).and_then(|b| b.columns.first()).map(|c| c.id) else { return Task::none() };
                let back = self.update(Msg::Back);
                let (r, t) = self.apply(Op::CreateTask { column: col, title: untitled().into(), body: None, index: Some(0), labels: None, priority: None, due: None });
                if let Ok(id) = r {
                    let o = self.update(Msg::Open(id));
                    self.draft = Some(id);
                    self.edit_from.clear();
                    self.edit = Some(Edit::Title(String::new()));
                    return Task::batch([back, t, o, focus(ID_INPUT)]);
                }
                return Task::batch([back, t]);
            }
            Msg::Drag(d) => return self.drag_msg(d),
            Msg::Open(id) => {
                // Campo e descrição abertos são da tarefa que sai: gravam antes de trocar.
                let t = Task::batch([self.commit_edit(false), self.finish_body()]);
                let d = if self.draft == Some(id) { Task::none() } else { self.drop_draft() };
                self.view = Some(View::Task(id));
                self.cal = None;
                self.hold = None;
                self.reparse(id);
                return Task::batch([t, d, self.sync_images()]);
            }
            Msg::Back => {
                let t = self.commit_edit(false);
                let b = Task::batch([self.finish_body(), self.drop_draft()]);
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
                let Some((task, saved)) = self.open_task().map(|x| (x.id, x.body.clone())) else { return t };
                let mut c = text_editor::Content::with_text(&saved);
                self.body_of = BodyOf { task, start: editor_text(&c), saved };
                c.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                self.body = Some(c);
                return Task::batch([t, focus(ID_BODY)]);
            }
            Msg::Body(a) => {
                if let Some(c) = self.body.as_mut() {
                    // Teto da descrição: não deixa crescer além (senão o texto se perderia ao gravar).
                    let grow = match &a {
                        text_editor::Action::Edit(text_editor::Edit::Paste(p)) => p.len(),
                        text_editor::Action::Edit(text_editor::Edit::Insert(ch)) => ch.len_utf8(),
                        text_editor::Action::Edit(text_editor::Edit::Enter | text_editor::Edit::Indent) => 4,
                        _ => 0,
                    };
                    let big = grow > 0 && grow + c.text().len() > store::limits::BODY;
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
            Msg::Pasted(Err(e)) => return self.fail(fmt(t!("colar imagem: {}", "pasting image: {}"), &[&e])),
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
            Msg::Archive(ids) => return self.archive(ids),
            Msg::Archived(done) => {
                let mut tasks = Vec::new();
                let (mut keys, mut failed, mut last, mut orphans) = (Vec::new(), 0usize, String::new(), Vec::new());
                for (id, r) in done {
                    self.archiving.remove(&id);
                    let key = self.store.as_ref().and_then(|s| s.task(id)).map(store::Task::key);
                    let r = r.and_then(|path| {
                        let (r, t) = self.apply(Op::ArchiveTask { task: id });
                        tasks.push(t);
                        // Gravou mas não saiu do quadro (saiu de Feito no meio): o `.md` não fica órfão.
                        r.inspect_err(|_| orphans.push(path))
                    });
                    match r {
                        Ok(_) => keys.extend(key),
                        Err(e) => {
                            failed += 1;
                            last = e;
                        }
                    }
                }
                if !orphans.is_empty() {
                    tasks.push(bg("devland-io", move || {
                        for p in orphans {
                            let _ = std::fs::remove_file(p);
                        }
                        Msg::Expired
                    }));
                }
                if failed > 0 {
                    let msg = if failed == 1 {
                        fmt(t!("Não deu para arquivar 1 tarefa ({}); ela continua no quadro", "Couldn't archive 1 task ({}); it stays on the board"), &[&last])
                    } else {
                        fmt(t!("Não deu para arquivar {} tarefas ({}); elas continuam no quadro", "Couldn't archive {} tasks ({}); they stay on the board"), &[&failed, &last])
                    };
                    tasks.push(self.fail(msg));
                } else if !keys.is_empty() {
                    let msg = if keys.len() == 1 { fmt(t!("{} arquivada", "{} archived"), &[&keys[0]]) } else { fmt(t!("{} tarefas arquivadas", "{} tasks archived"), &[&keys.len()]) };
                    tasks.push(self.notify(msg));
                }
                return Task::batch(tasks);
            }
            Msg::OpenArchive => {
                if let Some(dir) = self.dir.clone().filter(|_| !self.fixed) {
                    return bg("devland-launch", move || {
                        let p = io::archive_dir(&dir);
                        let _com = frog_devland_win::launch::com_sta();
                        let r = std::fs::create_dir_all(&p).map_err(|e| e.to_string());
                        Msg::OpenedArchive(r.and_then(|()| frog_devland_win::launch::launch(&frog_devland_win::launch::Target::Folder(p)).map_err(|e| e.to_string())))
                    });
                }
            }
            Msg::OpenedArchive(r) => {
                if let Err(e) = r {
                    return self.fail(fmt(t!("Não deu para abrir as arquivadas ({})", "Couldn't open archived tasks ({})"), &[&e]));
                }
            }
            Msg::CopyKey(id) => {
                let Some(key) = self.store.as_ref().and_then(|s| s.task(id)).map(store::Task::key) else { return Task::none() };
                self.copied = Some((id, std::time::Instant::now()));
                let expire = bg("devland-wait", || {
                    std::thread::sleep(COPIED_FOR);
                    Msg::CopiedExpired
                });
                return Task::batch([iced::clipboard::write(key), expire]);
            }
            Msg::CopiedExpired => {
                if self.copied.is_some_and(|(_, at)| at.elapsed() >= COPIED_FOR) {
                    self.copied = None;
                }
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
                        self.draft = None;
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
    /// Telas do roteiro de capturas (`debug-shot`): quadro, painel da 1ª tarefa, "Nova tarefa", arrasto parado.
    pub fn debug_steps(&self) -> usize {
        4
    }

    /// Dados fixos para capturas comparáveis: um quadro fictício em memória, hoje = 2026-12-12, sem
    /// gravar nada. Idempotente (o quadro é refeito igual, com os mesmos ids).
    #[cfg(feature = "fixture")]
    pub fn fixture(&mut self, _scenario: &str) {
        use store::{Op, Priority, Tone};
        if self.fixed {
            return;
        }
        // Criadas em 01/12/2026 (instante fixo: a data aparece no painel).
        const AT: u64 = 1_796_126_400;
        self.fixed = true;
        let mut s = Store::new();
        let b = s.active_board().map(|b| b.id).unwrap_or_default();
        let _ = s.apply(Op::UpdateBoard { board: b, name: Some("Produto".into()), emoji: Some("🚀".into()) }, AT);
        let cols: Vec<u64> = s.active_board().map(|b| b.columns.iter().map(|c| c.id).collect()).unwrap_or_default();
        let front = s.apply(Op::CreateLabel { board: b, name: "front".into(), tone: Some(Tone::Blue) }, AT).ok();
        let back = s.apply(Op::CreateLabel { board: b, name: "back".into(), tone: Some(Tone::Orange) }, AT).ok();
        let task = |s: &mut Store, col: usize, title: &str, body: &str, labels: Vec<Option<u64>>, priority: Option<Priority>, due: Option<&str>| {
            let column = cols.get(col).copied().unwrap_or_default();
            let labels = Some(labels.into_iter().flatten().collect());
            s.apply(Op::CreateTask { column, title: title.into(), body: (!body.is_empty()).then(|| body.into()), index: None, labels, priority, due: due.and_then(Date::parse) }, AT).ok()
        };
        let t1 = task(&mut s, 0, "Loja - Revisar o checkout", "## Contexto\nO botão de pagar some no **celular**.\n\n- Conferir no Safari\n- Conferir no Chrome", vec![front], Some(Priority::High), Some("2026-12-15"));
        task(&mut s, 0, "API - Paginar pedidos", "", vec![back], Some(Priority::Medium), None);
        task(&mut s, 0, "Escrever o changelog", "", vec![], None, Some("2026-12-10"));
        task(&mut s, 1, "App - Tela de login", "Fluxo com e-mail e código.", vec![front, back], Some(Priority::Urgent), None);
        task(&mut s, 2, "Configurar o CI", "", vec![back], None, None);
        if let Some(t) = t1 {
            for (text, done) in [("Reproduzir o erro", true), ("Corrigir o layout", false), ("Testar no celular", false)] {
                if let Ok(c) = s.apply(Op::AddCheck { task: t, text: text.into() }, AT) {
                    let _ = s.apply(Op::UpdateCheck { task: t, check: c, text: None, done: Some(done) }, AT);
                }
            }
        }
        self.store = Some(s);
        self.loading = false;
        self.writable = false;
        self.today = Date::parse("2026-12-12");
        self.error = None;
        self.hold = None;
        self.searching = false;
    }

    /// Vai para a tela `n` do roteiro (`debug-shot`): quadro, painel da 1ª tarefa, "Nova tarefa" aberta, arrasto parado.
    pub fn debug_step(&mut self, n: usize) -> Task<Msg> {
        let first = self.store.as_ref().and_then(Store::active_board).and_then(|b| b.columns.iter().flat_map(|c| c.tasks.iter()).next()).map(|t| t.id);
        let col = self.store.as_ref().and_then(Store::active_board).and_then(|b| b.columns.first()).map(|c| c.id);
        // Cada passo começa sem arrasto (o simulado do passo 3 não fica pendurado).
        self.drag = drag::Drag::default();
        // E sem gravar o campo do passo 2 (sair de um campo com texto cria a tarefa).
        self.edit = None;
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

/// Texto do editor sem o "\n" que ele acrescenta no fim.
fn editor_text(c: &text_editor::Content) -> String {
    let t = c.text();
    t.strip_suffix('\n').unwrap_or(&t).to_owned()
}

/// Descrição a gravar: `text` do editor, sabendo que ele abriu com `saved` e o store agora tem `now`. Se só
/// acrescentaram no fim (ex.: imagem pelo MCP), junta; se mudaram o resto, ficam as duas (`true` = avisar). Puro.
fn merge_body(text: String, saved: &str, now: &str) -> (String, bool) {
    if now == saved {
        return (text, false);
    }
    match now.strip_prefix(saved) {
        Some(added) => (text + added, false),
        None => (format!("{text}\n\n---\n\n{now}"), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasks() -> (Tasks, u64) {
        let s = Store::new();
        let col = s.active_board().unwrap().columns[0].id;
        (Tasks { store: Some(s), today: Date::parse("2026-12-12"), ..Tasks::default() }, col)
    }

    fn titles(t: &Tasks) -> Vec<String> {
        t.store.as_ref().and_then(Store::active_board).unwrap().columns.iter().flat_map(|c| c.tasks.iter().map(|x| x.title.clone())).collect()
    }

    /// Reiniciar na versão nova: o que falta gravar vai ao disco antes de sair, com o campo aberto junto.
    #[test]
    fn the_last_save_takes_what_is_pending() {
        let dir = std::env::temp_dir().join(format!("tasks-last-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mut t, col) = tasks();
        (t.dir, t.writable) = (Some(dir.clone()), true);
        assert!(t.last_save().is_none(), "nada a gravar");
        let _ = t.update(Msg::StartEdit(Edit::NewTask(col, "Aberta".into())));
        t.last_save().expect("há o que gravar")().unwrap();
        assert!(std::fs::read_to_string(dir.join("tasks.json")).unwrap().contains("Aberta"));
        assert!(t.last_save().is_none(), "já gravado");
        (t.dirty, t.writable) = (true, false);
        assert!(t.last_save().is_none(), "só leitura: o arquivo não é tocado");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn click_outside_saves_and_esc_discards() {
        let (mut t, col) = tasks();
        let _ = t.update(Msg::StartEdit(Edit::NewTask(col, "Ligar".into())));
        let _ = t.keyboard_lost();
        assert_eq!(titles(&t), ["Ligar"]);
        assert!(t.edit.is_none(), "clicar fora não reabre o campo");
        let _ = t.update(Msg::StartEdit(Edit::NewTask(col, "Outra".into())));
        let _ = t.update(Msg::Escape);
        assert_eq!(titles(&t), ["Ligar"]);
        let _ = t.update(Msg::StartEdit(Edit::NewTask(col, "Mais uma".into())));
        let _ = t.update(Msg::Submit);
        assert_eq!(titles(&t), ["Ligar", "Mais uma"]);
        assert!(matches!(&t.edit, Some(Edit::NewTask(_, v)) if v.is_empty()), "Enter reabre");
        // Editando o que já existe, a mesma regra.
        let id = new_task(&mut t, col, "Pagar", "");
        let rename = |t: &mut Tasks, v: &str| {
            let _ = t.update(Msg::Open(id));
            let _ = t.update(Msg::StartEdit(Edit::Title("Pagar".into())));
            let _ = t.update(Msg::Input(v.into()));
        };
        let title = |t: &Tasks| t.store.as_ref().unwrap().task(id).unwrap().title.clone();
        rename(&mut t, "Pagar hoje");
        let _ = t.update(Msg::Escape);
        assert!(t.edit.is_none() && t.open_id() == Some(id), "o painel fica");
        assert_eq!(title(&t), "Pagar");
        rename(&mut t, "Pagar hoje");
        let _ = t.keyboard_lost();
        assert_eq!(title(&t), "Pagar hoje");
    }

    fn body(t: &Tasks, id: u64) -> String {
        t.store.as_ref().unwrap().task(id).unwrap().body.clone()
    }

    fn new_task(t: &mut Tasks, col: u64, title: &str, b: &str) -> u64 {
        t.apply(Op::CreateTask { column: col, title: title.into(), body: Some(b.into()), index: None, labels: None, priority: None, due: None }).0.unwrap()
    }

    #[test]
    fn arquivar_so_com_disco_e_uma_vez() {
        let (mut t, col) = tasks();
        let id = new_task(&mut t, col, "a", "");
        let done = t.store.as_ref().unwrap().active_board().unwrap().columns[2].id;
        let move_to = |t: &mut Tasks, column| t.apply(Op::MoveTask { task: id, column, index: 0 }).0.unwrap();
        move_to(&mut t, done);
        t.dir = Some(PathBuf::from(r"C:\x\tasks"));
        let _ = t.update(Msg::Archive(vec![id]));
        assert!(t.archiving.is_empty() && t.error.is_some(), "só leitura: nada é gravado");
        (t.writable, t.error) = (true, None);
        let _ = t.update(Msg::Archive(vec![id]));
        let _ = t.update(Msg::Archive(vec![id]));
        assert_eq!(t.archiving.len(), 1, "clique duplo: uma gravação só");
        // O arquivo voltou gravado, mas a tarefa saiu de Feito no meio: fica no quadro, com aviso.
        move_to(&mut t, col);
        let _ = t.update(Msg::Archived(vec![(id, Ok(PathBuf::from(r"C:\x\tasks\arquivadas\F-1 a.md")))]));
        assert!(t.store.as_ref().unwrap().task(id).is_some() && t.error.is_some() && t.archiving.is_empty());
        move_to(&mut t, done);
        let _ = t.update(Msg::Archived(vec![(id, Ok(PathBuf::from(r"C:\x\tasks\arquivadas\F-1 a (2).md")))]));
        assert!(t.store.as_ref().unwrap().task(id).is_none());
        assert_eq!(t.notice.as_ref().map(|n| n.0.as_str()), Some("F-1 arquivada"));
    }

    #[test]
    fn chave_copiada_e_avisos_no_plural() {
        let (mut t, col) = tasks();
        let (a, b) = (new_task(&mut t, col, "a", ""), new_task(&mut t, col, "b", ""));
        let _ = t.update(Msg::CopyKey(a));
        assert_eq!(t.copied.map(|c| c.0), Some(a));
        let _ = t.update(Msg::CopiedExpired);
        assert!(t.copied.is_some(), "antes do tempo continua \"Copiada\"");
        t.copied = std::time::Instant::now().checked_sub(COPIED_FOR).map(|at| (a, at));
        let _ = t.update(Msg::CopiedExpired);
        assert!(t.copied.is_none());
        let _ = t.update(Msg::CopyKey(9999));
        assert!(t.copied.is_none(), "tarefa que não existe: nada a copiar");
        let done = t.store.as_ref().unwrap().active_board().unwrap().columns[2].id;
        for id in [a, b] {
            t.apply(Op::MoveTask { task: id, column: done, index: 0 }).0.unwrap();
        }
        let _ = t.update(Msg::Archived(vec![(a, Ok(PathBuf::from("a.md"))), (b, Ok(PathBuf::from("b.md")))]));
        assert_eq!(t.notice.as_ref().map(|n| n.0.as_str()), Some("2 tarefas arquivadas"));
        let _ = t.update(Msg::Archived(vec![(a, Err("disco cheio".into())), (b, Err("disco cheio".into()))]));
        assert_eq!(t.error.as_ref().map(|e| e.0.as_str()), Some("Não deu para arquivar 2 tarefas (disco cheio); elas continuam no quadro"));
    }

    fn type_body(t: &mut Tasks, s: &str) {
        let _ = t.update(Msg::Body(text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(s.into())))));
    }

    fn set_body(id: u64, b: &str) -> Op {
        Op::UpdateTask { task: id, title: None, body: Some(b.into()), labels: None, priority: None, due: None }
    }

    #[test]
    fn body_stays_with_its_task() {
        let (mut t, col) = tasks();
        let (a, b) = (new_task(&mut t, col, "A", "corpo A"), new_task(&mut t, col, "B", "corpo B"));
        let _ = t.update(Msg::Open(a));
        let _ = t.update(Msg::BodyEdit);
        type_body(&mut t, "!");
        let _ = t.update(Msg::Open(b));
        let _ = t.update(Msg::Back);
        assert_eq!((body(&t, a).as_str(), body(&t, b).as_str()), ("corpo A!", "corpo B"));
        // Rascunho só com descrição sobrevive a abrir outro cartão.
        let _ = t.update(Msg::NewTop);
        let d = t.open_id().unwrap();
        let _ = t.update(Msg::BodyEdit);
        type_body(&mut t, "nota");
        let _ = t.update(Msg::Open(b));
        assert_eq!(body(&t, d), "nota");
    }

    #[test]
    fn outside_changes_are_kept() {
        let (mut t, col) = tasks();
        let a = new_task(&mut t, col, "A", "texto");
        let _ = t.update(Msg::Open(a));
        // Abrir e fechar sem digitar não desfaz o que mudou por fora.
        let _ = t.update(Msg::BodyEdit);
        let _ = t.apply_external(set_body(a, "novo"));
        let _ = t.update(Msg::BodyDone);
        assert_eq!(body(&t, a), "novo");
        let _ = t.update(Msg::StartEdit(Edit::Title("A".into())));
        let _ = t.apply_external(Op::UpdateTask { task: a, title: Some("B".into()), body: None, labels: None, priority: None, due: None });
        let _ = t.keyboard_lost();
        assert_eq!(titles(&t), ["B"]);
        assert_eq!(merge_body("ab".into(), "a", "a"), ("ab".into(), false));
        assert_eq!(merge_body("ab".into(), "a", "a+img"), ("ab+img".into(), false));
        assert_eq!(merge_body("ab".into(), "a", "z"), ("ab\n\n---\n\nz".into(), true));
    }

    #[test]
    fn switching_board_closes_the_task() {
        let (mut t, col) = tasks();
        let a = new_task(&mut t, col, "A", "x");
        let first = t.store.as_ref().unwrap().active;
        let _ = t.update(Msg::Open(a));
        let _ = t.update(Msg::StartEdit(Edit::BoardName("Um".into())));
        let _ = t.update(Msg::Input("Renomeado".into()));
        let _ = t.apply_external(Op::CreateBoard { name: "Dois".into(), emoji: None });
        assert!(t.view_now() == View::Board && t.edit.is_none());
        let s = t.store.as_ref().unwrap();
        assert_eq!(s.boards.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Renomeado", "Dois"]);
        // "Confirmar exclusão" vale para o quadro do menu, não para o que o MCP abriu depois.
        let _ = t.picked(Menu::Board(first), 3);
        assert_eq!(t.store.as_ref().unwrap().boards.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Dois"]);
    }

    #[test]
    fn blank_draft_goes_away() {
        let (mut t, _) = tasks();
        let _ = t.update(Msg::NewTop);
        assert_eq!(titles(&t), ["Sem título"]);
        let _ = t.update(Msg::Escape);
        assert!(titles(&t).is_empty() && t.view_now() == View::Board, "Esc sem escrever");
        let _ = t.update(Msg::NewTop);
        let _ = t.update(Msg::NewTop);
        assert_eq!(titles(&t).len(), 1, "a anterior, vazia, some");
        // Perder o foco (menu nativo de prioridade) não apaga; com algo mudado, fica ao fechar.
        let _ = t.keyboard_lost();
        let id = t.open_id().unwrap();
        let _ = t.apply(Op::UpdateTask { task: id, title: None, body: None, labels: None, priority: Some(Some(Priority::High)), due: None });
        let _ = t.update(Msg::Back);
        assert_eq!(titles(&t), ["Sem título"]);
        let _ = t.update(Msg::NewTop);
        let _ = t.update(Msg::Input("Escrita".into()));
        let _ = t.update(Msg::Back);
        assert_eq!(titles(&t), ["Escrita", "Sem título"]);
    }
}
