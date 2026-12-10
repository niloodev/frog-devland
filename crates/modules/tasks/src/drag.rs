//! Arrastar cartões (entre/dentro de colunas) e colunas. Apertar num cartão/cabeçalho arma; o mouse
//! global (só enquanto apertado) ativa depois de 4 px; as zonas de soltar (só desenhadas ativas) dizem o
//! alvo; soltar aplica `MoveTask`/`MoveColumn`. Apertar e soltar sem mexer = clique (abre a tarefa).
use crate::store::Op;
use crate::{Msg as Top, Tasks};
use iced::{Point, Task, mouse};

/// O que foi pego.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grab {
    /// Cartão.
    Task(u64),
    /// Coluna (pelo cabeçalho).
    Column(u64),
}

/// Onde soltar (posições antes de tirar o item do lugar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Na coluna `col`, antes do cartão `index` (`len` = fim).
    Task { col: u64, index: usize },
    /// Antes da coluna `index`.
    Column { index: usize },
}

/// Mensagens do arrasto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Msg {
    /// Apertou.
    Press(Grab),
    /// Mouse (janela, DIPs).
    Cursor(Point),
    /// Cursor sobre uma zona.
    Over(Target),
    /// Soltou.
    Release,
}

/// Distância para virar arrasto (DIPs).
const START: f32 = 4.0;

/// Estado.
#[derive(Debug, Clone, Default)]
pub struct Drag {
    /// Pego (botão apertado).
    pub grab: Option<Grab>,
    origin: Option<Point>,
    /// Cursor atual (janela).
    pub cursor: Point,
    on: bool,
    /// Alvo atual.
    pub target: Option<Target>,
}

impl Drag {
    /// Botão apertado sobre algo.
    pub fn pressed(&self) -> bool {
        self.grab.is_some()
    }

    /// Arrastando de fato.
    pub fn active(&self) -> bool {
        self.on && self.grab.is_some()
    }

    /// Arrastando um cartão.
    pub fn task(&self) -> Option<u64> {
        match self.grab {
            Some(Grab::Task(id)) if self.on => Some(id),
            _ => None,
        }
    }

    /// Arrastando uma coluna.
    pub fn column(&self) -> Option<u64> {
        match self.grab {
            Some(Grab::Column(id)) if self.on => Some(id),
            _ => None,
        }
    }
}

/// Mouse global durante o aperto.
pub fn mouse(e: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    match e {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Msg::Cursor(position)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Msg::Release),
        _ => None,
    }
}

/// Arrastando: só a soltura vira mensagem (o fantasma segue o cursor sozinho, `ui::follow::follow`).
pub fn release(e: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    match e {
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Msg::Release),
        _ => None,
    }
}

/// Posição final no `Vec` depois de tirar o item de `from` (mesma lista) e inserir antes de `to`. Pura.
pub fn final_index(from: Option<usize>, to: usize) -> usize {
    match from {
        Some(f) if to > f => to - 1,
        _ => to,
    }
}

impl Tasks {
    pub(crate) fn drag_msg(&mut self, m: Msg) -> Task<Top> {
        match m {
            Msg::Press(g) => {
                // Filtrando/pesquisando, os índices visíveis não são os reais: só clique.
                self.drag = Drag { grab: Some(g), ..Drag::default() };
            }
            Msg::Cursor(p) => {
                let d = &mut self.drag;
                let o = *d.origin.get_or_insert(p);
                d.cursor = p;
                if !d.on && d.grab.is_some() && (p.x - o.x).hypot(p.y - o.y) >= START && !self.filtering() {
                    self.drag.on = true;
                    let c = self.commit_edit(false);
                    return c;
                }
            }
            Msg::Over(t) => {
                if self.drag.on {
                    self.drag.target = Some(t);
                }
            }
            Msg::Release => {
                let d = std::mem::take(&mut self.drag);
                match (d.grab, d.on, d.target) {
                    (Some(Grab::Task(id)), false, _) => return self.update(Top::Open(id)),
                    (Some(Grab::Task(id)), true, Some(Target::Task { col, index })) => {
                        let Some(s) = self.store.as_ref() else { return Task::none() };
                        let Some((b, c, i)) = s.task_pos(id) else { return Task::none() };
                        let same = s.boards[b].columns[c].id == col;
                        let at = final_index(same.then_some(i), index);
                        if same && at == i {
                            return Task::none();
                        }
                        return self.apply(Op::MoveTask { task: id, column: col, index: at }).1;
                    }
                    (Some(Grab::Column(id)), true, Some(Target::Column { index })) => {
                        let Some((_, c)) = self.store.as_ref().and_then(|s| s.column_pos(id)) else { return Task::none() };
                        let at = final_index(Some(c), index);
                        if at == c {
                            return Task::none();
                        }
                        return self.apply(Op::MoveColumn { column: id, index: at }).1;
                    }
                    _ => {}
                }
            }
        }
        Task::none()
    }

    /// Pesquisa ou filtro ligados (cartões escondidos).
    pub(crate) fn filtering(&self) -> bool {
        !self.query.trim().is_empty() || self.filter.active()
    }
}

#[cfg(test)]
mod tests {
    use super::final_index;

    #[test]
    fn index_after_removal() {
        assert_eq!(final_index(Some(1), 3), 2, "descendo na mesma coluna");
        assert_eq!(final_index(Some(3), 1), 1, "subindo");
        assert_eq!(final_index(None, 2), 2, "outra coluna");
    }
}
