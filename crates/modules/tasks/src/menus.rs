//! Menus nativos do Windows (quadro, filtro, coluna, propriedades da tarefa). Montados aqui, mostrados em
//! `devland-menu` (laço modal fora da UI); a escolha volta como `Msg::Picked(menu, id)`.
use crate::store::{Op, Priority, Tone};
use crate::{Edit, Menu, Msg, Tasks, View};
use frog_devland_i18n::{fmt, t};
use frog_devland_win::menu::Item;
use iced::Task;

/// Emojis do título do quadro.
const EMOJIS: [&str; 10] = ["📋", "🚀", "🐸", "💡", "🎯", "🛠️", "📚", "🏠", "🎨", "🔥"];

fn act(id: u32, label: impl Into<String>) -> Item {
    Item::Action { id, label: label.into(), enabled: true }
}

fn check(id: u32, label: impl Into<String>, checked: bool) -> Item {
    Item::Check { id, label: label.into(), checked }
}

fn show(menu: Menu, items: Vec<Item>, dark: bool) -> Task<Msg> {
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let ok = std::thread::Builder::new().name("devland-menu".into()).stack_size(256 * 1024).spawn(move || {
            let _ = tx.send(frog_devland_win::menu::popup(&items, None, dark).unwrap_or(0));
        });
        if ok.is_err() {
            return Msg::Picked(menu, 0);
        }
        Msg::Picked(menu, rx.await.unwrap_or(0))
    })
}

fn tones(base: u32) -> Vec<Item> {
    Tone::ALL.iter().enumerate().map(|(i, t)| act(base + i as u32, t.label())).collect()
}

impl Tasks {
    pub(crate) fn board_menu(&mut self) -> Task<Msg> {
        let Some(s) = self.store.as_ref() else { return Task::none() };
        let active = s.active_board().map(|b| b.id);
        let mut items: Vec<Item> = s.boards.iter().enumerate().map(|(i, b)| check(1000 + i as u32, format!("{} {}", if b.emoji.is_empty() { "📋" } else { &b.emoji }, b.name), Some(b.id) == active)).collect();
        items.push(Item::Separator);
        items.push(act(1, t!("Novo quadro", "New board")));
        items.push(act(2, t!("Renomear quadro", "Rename board")));
        items.push(Item::Sub { label: t!("Ícone", "Icon").into(), items: EMOJIS.iter().enumerate().map(|(i, e)| act(2000 + i as u32, *e)).collect() });
        items.push(Item::Separator);
        items.push(act(4, t!("Abrir arquivadas", "Open archived")));
        if s.boards.len() > 1 {
            let n = s.active_board().map_or(0, crate::store::Board::task_count);
            items.push(Item::Separator);
            items.push(Item::Sub { label: if n == 1 { t!("Excluir quadro (1 tarefa)", "Delete board (1 task)").to_owned() } else { fmt(t!("Excluir quadro ({} tarefas)", "Delete board ({} tasks)"), &[&n]) }, items: vec![act(3, t!("Confirmar exclusão", "Confirm delete"))] });
        }
        show(Menu::Board(active.unwrap_or_default()), items, self.dark)
    }

    pub(crate) fn filter_menu(&mut self) -> Task<Msg> {
        let Some(b) = self.store.as_ref().and_then(crate::store::Store::active_board) else { return Task::none() };
        let mut items: Vec<Item> = Vec::new();
        for (i, l) in b.labels.iter().enumerate() {
            items.push(check(1000 + i as u32, &l.name, self.filter.labels.contains(&l.id)));
        }
        if !b.labels.is_empty() {
            items.push(Item::Separator);
        }
        for (i, p) in Priority::ALL.iter().enumerate().rev() {
            items.push(check(2000 + i as u32, fmt(t!("Prioridade {}", "Priority: {}"), &[&p.label().to_lowercase()]), self.filter.priorities.contains(p)));
        }
        items.push(Item::Separator);
        items.push(check(3, t!("Só atrasadas", "Only overdue"), self.filter.late));
        items.push(Item::Action { id: 4, label: t!("Limpar filtros", "Clear filters").into(), enabled: self.filter.active() });
        show(Menu::Filter, items, self.dark)
    }

    pub(crate) fn column_menu(&mut self, col: u64) -> Task<Msg> {
        let Some((b, c)) = self.store.as_ref().and_then(|s| s.column_pos(col)) else { return Task::none() };
        let s = self.store.as_ref().expect("checado acima");
        let n_cols = s.boards[b].columns.len();
        let n = s.boards[b].columns[c].tasks.len();
        let mut items = vec![
            act(1, t!("Renomear", "Rename")),
            Item::Sub { label: t!("Cor", "Color").into(), items: tones(100) },
            check(6, t!("Coluna de concluídas", "Done column"), s.boards[b].columns[c].is_done()),
            act(5, t!("Nova tarefa", "New task")),
            Item::Separator,
            Item::Action { id: 2, label: t!("Mover para a esquerda", "Move left").into(), enabled: c > 0 },
            Item::Action { id: 3, label: t!("Mover para a direita", "Move right").into(), enabled: c + 1 < n_cols },
            Item::Separator,
        ];
        // Concluídas saem do quadro para a pasta de arquivadas (um `.md` cada).
        if s.boards[b].columns[c].is_done() && n > 0 {
            items.push(act(7, fmt(t!("Arquivar todas ({})", "Archive all ({})"), &[&n])));
            items.push(Item::Separator);
        }
        if n == 0 {
            items.push(act(4, t!("Excluir coluna", "Delete column")));
        } else {
            items.push(Item::Sub { label: fmt(if n == 1 { t!("Excluir coluna e {} tarefa", "Delete column and {} task") } else { t!("Excluir coluna e {} tarefas", "Delete column and {} tasks") }, &[&n]), items: vec![act(4, t!("Confirmar exclusão", "Confirm delete"))] });
        }
        show(Menu::Column(col), items, self.dark)
    }

    pub(crate) fn page_menu(&mut self, which: Menu) -> Task<Msg> {
        let (Some(s), View::Task(id)) = (self.store.as_ref(), self.view_now()) else { return Task::none() };
        let (Some((b, c, _)), Some(t)) = (s.task_pos(id), s.task(id)) else { return Task::none() };
        let board = &s.boards[b];
        let items = match which {
            Menu::Status => board.columns.iter().enumerate().map(|(i, col)| check(1000 + i as u32, &col.name, i == c)).collect(),
            Menu::Priority => {
                let mut v: Vec<Item> = Priority::ALL.iter().enumerate().rev().map(|(i, p)| check(1000 + i as u32, p.label(), t.priority == Some(*p))).collect();
                v.push(Item::Separator);
                v.push(Item::Action { id: 1, label: t!("Sem prioridade", "No priority").into(), enabled: t.priority.is_some() });
                v
            }
            Menu::Labels => {
                let mut v: Vec<Item> = board.labels.iter().enumerate().map(|(i, l)| check(1000 + i as u32, &l.name, t.labels.contains(&l.id))).collect();
                if !v.is_empty() {
                    v.push(Item::Separator);
                }
                v.push(act(1, t!("Nova etiqueta…", "New label…")));
                if !board.labels.is_empty() {
                    let colors = board.labels.iter().enumerate().map(|(li, l)| Item::Sub { label: l.name.clone(), items: tones(3000 + li as u32 * 16) }).collect();
                    v.push(Item::Sub { label: t!("Cor da etiqueta", "Label color").into(), items: colors });
                    let del = board.labels.iter().enumerate().map(|(li, l)| act(4000 + li as u32, &l.name)).collect();
                    v.push(Item::Sub { label: t!("Excluir etiqueta", "Delete label").into(), items: del });
                }
                v
            }
            _ => return Task::none(),
        };
        show(which, items, self.dark)
    }

    pub(crate) fn picked(&mut self, menu: Menu, id: u32) -> Task<Msg> {
        if id == 0 {
            return Task::none();
        }
        let Some(s) = self.store.as_ref() else { return Task::none() };
        let Some(active) = s.active_board() else { return Task::none() };
        // O quadro de quando o menu abriu: o MCP pode ter trocado o aberto enquanto isso.
        let board = match menu {
            Menu::Board(id) => match s.board_index(id) {
                Some(i) => &s.boards[i],
                None => return Task::none(),
            },
            _ => active,
        };
        let (bid, labels): (u64, Vec<u64>) = (board.id, board.labels.iter().map(|l| l.id).collect());
        let cols: Vec<u64> = board.columns.iter().map(|c| c.id).collect();
        let open = match self.view_now() {
            View::Task(t) => Some(t),
            View::Board => None,
        };
        // Painel fechado (quadro trocado) com um menu dele ainda na tela: nada a fazer.
        if open.is_none() && matches!(menu, Menu::Status | Menu::Priority | Menu::Labels) {
            return Task::none();
        }
        let op = match (menu, id) {
            (Menu::Board(_), 1) => Some(Op::CreateBoard { name: t!("Novo quadro", "New board").into(), emoji: Some("🚀".into()) }),
            (Menu::Board(_), 2) if bid != active.id => None,
            (Menu::Board(_), 2) => {
                let name = board.name.clone();
                return self.update(Msg::StartEdit(Edit::BoardName(name)));
            }
            (Menu::Board(_), 3) => Some(Op::DeleteBoard { board: bid }),
            (Menu::Board(_), 4) => return self.update(Msg::OpenArchive),
            (Menu::Board(_), i @ 1000..2000) => s.boards.get((i - 1000) as usize).map(|b| Op::SetActive { board: b.id }),
            (Menu::Board(_), i @ 2000..3000) => EMOJIS.get((i - 2000) as usize).map(|e| Op::UpdateBoard { board: bid, name: None, emoji: Some((*e).into()) }),
            (Menu::Filter, 3) => {
                self.filter.late = !self.filter.late;
                None
            }
            (Menu::Filter, 4) => {
                self.filter = crate::Filter::default();
                None
            }
            (Menu::Filter, i @ 1000..2000) => {
                if let Some(l) = labels.get((i - 1000) as usize) {
                    toggle(&mut self.filter.labels, *l);
                }
                None
            }
            (Menu::Filter, i @ 2000..3000) => {
                if let Some(p) = Priority::ALL.get((i - 2000) as usize) {
                    toggle(&mut self.filter.priorities, *p);
                }
                None
            }
            (Menu::Column(c), 1) => {
                let name = s.column_pos(c).map(|(b, i)| s.boards[b].columns[i].name.clone()).unwrap_or_default();
                return self.update(Msg::StartEdit(Edit::ColumnName(c, name)));
            }
            (Menu::Column(c), 5) => return self.update(Msg::StartEdit(Edit::NewTask(c, String::new()))),
            (Menu::Column(c), 2 | 3) => s.column_pos(c).map(|(_, i)| Op::MoveColumn { column: c, index: if id == 2 { i.saturating_sub(1) } else { i + 1 } }),
            (Menu::Column(c), 4) => Some(Op::DeleteColumn { column: c }),
            (Menu::Column(c), 7) => {
                let ids = s.column_pos(c).map(|(b, i)| s.boards[b].columns[i].tasks.iter().map(|t| t.id).collect()).unwrap_or_default();
                return self.update(Msg::Archive(ids));
            }
            (Menu::Column(c), 6) => s.column_pos(c).map(|(b, i)| Op::UpdateColumn { column: c, name: None, tone: None, done: Some(!s.boards[b].columns[i].is_done()) }),
            (Menu::Column(c), i @ 100..109) => Some(Op::UpdateColumn { column: c, name: None, tone: Tone::ALL.get((i - 100) as usize).copied(), done: None }),
            (Menu::Status, i @ 1000..2000) => match (open, cols.get((i - 1000) as usize)) {
                (Some(t), Some(col)) => Some(Op::MoveTask { task: t, column: *col, index: 0 }),
                _ => None,
            },
            (Menu::Priority, 1) => open.map(|t| Op::UpdateTask { task: t, title: None, body: None, labels: None, priority: Some(None), due: None }),
            (Menu::Priority, i @ 1000..2000) => open.zip(Priority::ALL.get((i - 1000) as usize)).map(|(t, p)| Op::UpdateTask { task: t, title: None, body: None, labels: None, priority: Some(Some(*p)), due: None }),
            (Menu::Labels, 1) => return self.update(Msg::StartEdit(Edit::NewLabel(String::new()))),
            (Menu::Labels, i @ 1000..2000) => open.zip(labels.get((i - 1000) as usize)).map(|(t, l)| Op::ToggleLabel { task: t, label: *l }),
            (Menu::Labels, i @ 3000..4000) => {
                let (li, ti) = (((i - 3000) / 16) as usize, ((i - 3000) % 16) as usize);
                labels.get(li).zip(Tone::ALL.get(ti)).map(|(l, t)| Op::UpdateLabel { label: *l, name: None, tone: Some(*t) })
            }
            (Menu::Labels, i @ 4000..5000) => labels.get((i - 4000) as usize).map(|l| Op::DeleteLabel { label: *l }),
            _ => None,
        };
        match op {
            Some(op) => {
                let (_, t) = self.apply(op);
                Task::batch([t, self.sync_images()])
            }
            None => Task::none(),
        }
    }
}

fn toggle<T: PartialEq>(v: &mut Vec<T>, x: T) {
    match v.iter().position(|y| *y == x) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(x),
    }
}
