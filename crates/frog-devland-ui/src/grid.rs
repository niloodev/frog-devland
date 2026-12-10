//! Editor da grade das ilhas ([`frog_devland_config::grid`]): mostra as células e as ilhas e deixa
//! mover (arrastar) e redimensionar (bordas/cantos; empurra a vizinha, [`grid::push`]) encaixando em células, sem sobrepor. Usado pelo modo
//! layout (tela cheia) e pelo mapa das Opções (mini). Estado puro; a view só desenha.
use crate::icons::{self, Icon};
use crate::{CAPTION, FONT, Look, RADIUS_CARD, RADIUS_CONTROL, SPACE_XS, strong};
use frog_devland_config::grid::{self, Cells};
use frog_devland_config::{Island, MonitorSel};
use iced::widget::{Column, Space, Stack, container, mouse_area, pin, sensor, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Size, mouse};

/// Uma ilha no editor.
#[derive(Debug, Clone, PartialEq)]
pub struct GridItem {
    /// `[[island]] id`.
    pub id: String,
    /// Nome mostrado.
    pub label: String,
    /// Ícone do módulo.
    pub icon: Icon,
    /// Células atuais.
    pub cells: Cells,
    /// Monitores (decide quem pode colidir).
    pub monitor: MonitorSel,
}

impl GridItem {
    /// Da config (nome e ícone pelo módulo).
    pub fn from_island(s: &Island) -> Self {
        let (label, icon) = match s.module.as_str() {
            "tasks" => ("Task Land", icons::TASKS),
            "nilo" => ("Dev", icons::DEV_TOOLS),
            _ => ("Ilha", icons::APPS),
        };
        Self { id: s.id.clone(), label: label.into(), icon, cells: s.cells(), monitor: s.monitor }
    }

    /// Pode dividir monitor com `o` (colidir).
    pub fn shares(&self, o: &Self) -> bool {
        !matches!((self.monitor, o.monitor), (MonitorSel::Primary, MonitorSel::Secondary) | (MonitorSel::Secondary, MonitorSel::Primary))
    }
}

/// Mensagens do editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridMsg {
    /// Tamanho da área (DIPs).
    Size(Size),
    /// Cursor (relativo à área).
    Move(Point),
    /// Botão esquerdo apertado.
    Press,
    /// Botão solto.
    Release,
    /// Cursor saiu.
    Exit,
}

#[derive(Debug, Clone, PartialEq)]
enum Drag {
    /// Movendo o item `i`, pego na célula `(dx, dy)` relativa ao canto.
    Move { i: usize, dx: u8, dy: u8, preview: Cells },
    /// Redimensionando pelas bordas `edges` (bits: 1 esq., 2 dir., 4 cima, 8 baixo).
    Resize { i: usize, edges: u8, preview: Cells, pushed: Vec<(usize, Cells)> },
}

/// Vizinhas empurradas na prévia: (índice, células).
type Pushed<'a> = &'a [(usize, Cells)];

/// Células mínimas que uma vizinha empurrada mantém (largura e altura).
pub const MIN_PUSHED: u8 = 2;

/// Estado do editor.
#[derive(Debug, Clone, Default)]
pub struct GridEdit {
    /// Ilhas (o editor muda `cells` ao soltar um arrasto válido).
    pub items: Vec<GridItem>,
    size: Size,
    cursor: Option<Point>,
    drag: Option<Drag>,
    /// Espaço fixo entre células (modo layout: o mesmo `space.edge` das ilhas); `None` = proporcional.
    pub gap: Option<f32>,
}

/// Faixa da borda que redimensiona (DIPs; menor no mapa pequeno).
fn edge_band(size: Size) -> f32 {
    (size.width / f32::from(grid::COLS) / 4.0).clamp(4.0, 12.0)
}

impl GridEdit {
    /// Editor com estas ilhas.
    pub fn new(items: Vec<GridItem>) -> Self {
        Self { items, ..Self::default() }
    }

    /// Troca as ilhas (config recarregada) sem perder o tamanho; cancela arrasto.
    pub fn set_items(&mut self, items: Vec<GridItem>) {
        self.items = items;
        self.drag = None;
    }

    fn rect(&self, c: Cells, gap: f32) -> (f32, f32, f32, f32) {
        grid::rect((self.size.width, self.size.height), gap, c)
    }

    fn gap(&self) -> f32 {
        self.gap.unwrap_or((self.size.width / 120.0).clamp(2.0, 16.0))
    }

    /// Item e bordas sob o ponto (bordas = 0: meio, move).
    fn hit(&self, p: Point) -> Option<(usize, u8)> {
        let (gap, band) = (self.gap(), edge_band(self.size));
        self.items.iter().enumerate().rev().find_map(|(i, it)| {
            let (x, y, w, h) = self.rect(it.cells, gap);
            if p.x < x - band / 2.0 || p.x > x + w + band / 2.0 || p.y < y - band / 2.0 || p.y > y + h + band / 2.0 {
                return None;
            }
            let mut e = 0u8;
            if p.x < x + band {
                e |= 1;
            } else if p.x > x + w - band {
                e |= 2;
            }
            if p.y < y + band {
                e |= 4;
            } else if p.y > y + h - band {
                e |= 8;
            }
            Some((i, e))
        })
    }

    fn conflicts(&self, i: usize, c: Cells) -> bool {
        let me = &self.items[i];
        self.items.iter().enumerate().any(|(j, o)| j != i && me.shares(o) && o.cells.overlaps(c))
    }

    /// Redimensionar `i` para `want` empurrando as vizinhas do mesmo monitor: área final e vizinhas mudadas.
    fn push(&self, i: usize, want: Cells) -> (Cells, Vec<(usize, Cells)>) {
        let me = &self.items[i];
        let idx: Vec<usize> = (0..self.items.len()).filter(|&j| j != i && me.shares(&self.items[j])).collect();
        let others: Vec<Cells> = idx.iter().map(|&j| self.items[j].cells).collect();
        match grid::push(me.cells, want, &others, MIN_PUSHED) {
            Some((c, out)) => (c, idx.into_iter().zip(out).filter(|(j, c)| self.items[*j].cells != *c).collect()),
            None => (me.cells, Vec::new()),
        }
    }

    /// Aplica uma mensagem; devolve os índices dos itens que mudaram (arrasto válido solto).
    pub fn update(&mut self, m: GridMsg) -> Vec<usize> {
        self.apply(m).unwrap_or_default()
    }

    fn apply(&mut self, m: GridMsg) -> Option<Vec<usize>> {
        match m {
            GridMsg::Size(s) => self.size = s,
            GridMsg::Exit => self.cursor = None,
            GridMsg::Move(p) => {
                self.cursor = Some(p);
                let area = (self.size.width, self.size.height);
                let (cx, cy) = grid::cell_at(area, (p.x, p.y));
                match self.drag.clone() {
                    Some(Drag::Move { i, dx, dy, .. }) => {
                        let it = self.items[i].cells;
                        let x = cx.saturating_sub(dx).min(grid::COLS - it.w);
                        let y = cy.saturating_sub(dy).min(grid::ROWS - it.h);
                        self.drag = Some(Drag::Move { i, dx, dy, preview: Cells { x, y, ..it } });
                    }
                    Some(Drag::Resize { i, edges, .. }) => {
                        let c = self.items[i].cells;
                        let (mut x0, mut y0, mut x1, mut y1) = (c.x, c.y, c.x + c.w, c.y + c.h);
                        if edges & 1 != 0 {
                            x0 = cx.min(x1 - 1);
                        }
                        if edges & 2 != 0 {
                            x1 = (cx + 1).max(x0 + 1);
                        }
                        if edges & 4 != 0 {
                            y0 = cy.min(y1 - 1);
                        }
                        if edges & 8 != 0 {
                            y1 = (cy + 1).max(y0 + 1);
                        }
                        let (preview, pushed) = self.push(i, Cells { x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
                        self.drag = Some(Drag::Resize { i, edges, preview, pushed });
                    }
                    None => {}
                }
            }
            GridMsg::Press => {
                let p = self.cursor?;
                let (i, edges) = self.hit(p)?;
                let c = self.items[i].cells;
                self.drag = Some(if edges == 0 {
                    let (cx, cy) = grid::cell_at((self.size.width, self.size.height), (p.x, p.y));
                    Drag::Move { i, dx: cx.saturating_sub(c.x), dy: cy.saturating_sub(c.y), preview: c }
                } else {
                    Drag::Resize { i, edges, preview: c, pushed: Vec::new() }
                });
            }
            GridMsg::Release => {
                let (i, preview, pushed) = match self.drag.take()? {
                    Drag::Move { i, preview, .. } => (i, preview, Vec::new()),
                    Drag::Resize { i, preview, pushed, .. } => (i, preview, pushed),
                };
                for (j, c) in &pushed {
                    self.items[*j].cells = *c;
                }
                if preview != self.items[i].cells && preview.valid() && !self.conflicts(i, preview) {
                    self.items[i].cells = preview;
                    return Some(std::iter::once(i).chain(pushed.iter().map(|(j, _)| *j)).collect());
                }
            }
        }
        None
    }

    /// Arrastando agora.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Desenha a grade. `big` = modo layout (rótulos maiores).
    pub fn view<'a>(&'a self, l: &Look, big: bool) -> Element<'a, GridMsg> {
        let gap = self.gap();
        let mut layers: Vec<Element<'a, GridMsg>> = Vec::new();
        let cell_bg = l.subtle_fill()[0];
        let stroke = l.stroke();
        let r_cell = if big { RADIUS_CARD } else { RADIUS_CONTROL };
        if self.size.width > 0.0 {
            for y in 0..grid::ROWS {
                for x in 0..grid::COLS {
                    let (px, py, w, h) = self.rect(Cells { x, y, w: 1, h: 1 }, gap);
                    let cell = container(Space::new()).width(w).height(h).style(move |_| container::Style {
                        background: Some(Background::Color(cell_bg)),
                        border: Border { radius: r_cell.into(), width: 1.0, color: stroke },
                        ..Default::default()
                    });
                    layers.push(pin(cell).x(px).y(py).into());
                }
            }
            let (dragged, pushed): (Option<(usize, Cells)>, Pushed<'_>) = match &self.drag {
                Some(Drag::Move { i, preview, .. }) => (Some((*i, *preview)), &[]),
                Some(Drag::Resize { i, preview, pushed, .. }) => (Some((*i, *preview)), pushed),
                None => (None, &[]),
            };
            for (i, it) in self.items.iter().enumerate() {
                let (cells, active) = match dragged {
                    Some((j, p)) if j == i => (p, true),
                    _ => (pushed.iter().find(|(j, _)| *j == i).map_or(it.cells, |(_, c)| *c), false),
                };
                let bad = active && self.conflicts(i, cells);
                let tone = if bad { l.critical() } else { l.accent };
                let (px, py, w, h) = self.rect(cells, gap);
                let size_txt = format!("{} × {}", cells.w, cells.h);
                let ic = if big { 24.0 } else { 12.0 };
                let mut col = Column::new().push(icons::icon(it.icon, ic, tone)).align_x(Alignment::Center).spacing(SPACE_XS);
                if big || w > 56.0 {
                    let name = if big { strong(l, it.label.clone()) } else { crate::caption(l, it.label.clone()) };
                    col = col.push(name.color(l.text()));
                }
                if big {
                    col = col.push(text(size_txt).size(CAPTION.0).font(FONT).color(l.text_secondary()));
                }
                let fill = Color { a: if active { 0.32 } else { 0.18 }, ..tone };
                let border = Color { a: if active { 1.0 } else { 0.7 }, ..tone };
                let tile = container(col).center(Length::Fill).width(w).height(h).style(move |_| container::Style {
                    background: Some(Background::Color(fill)),
                    border: Border { radius: r_cell.into(), width: if active { 2.0 } else { 1.0 }, color: border },
                    ..Default::default()
                });
                layers.push(pin(tile).x(px).y(py).into());
            }
        }
        // Cursor: mão no meio de uma ilha, setas nas bordas.
        let drag_edges = match &self.drag {
            Some(Drag::Resize { edges, .. }) => Some(*edges),
            _ => None,
        };
        let interaction = match (self.drag.as_ref(), drag_edges, self.cursor.and_then(|p| self.hit(p))) {
            (Some(Drag::Move { .. }), ..) => mouse::Interaction::Grabbing,
            (_, Some(edges), _) | (None, _, Some((_, edges @ 1..))) => match edges {
                5 | 10 => mouse::Interaction::ResizingDiagonallyDown,
                6 | 9 => mouse::Interaction::ResizingDiagonallyUp,
                1 | 2 => mouse::Interaction::ResizingHorizontally,
                _ => mouse::Interaction::ResizingVertically,
            },
            (None, _, Some(_)) => mouse::Interaction::Grab,
            _ => mouse::Interaction::default(),
        };
        let input = mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_move(GridMsg::Move)
            .on_press(GridMsg::Press)
            .on_release(GridMsg::Release)
            .on_exit(GridMsg::Exit)
            .interaction(interaction);
        layers.push(input.into());
        let stack = Stack::with_children(layers).width(Length::Fill).height(Length::Fill);
        sensor(stack).on_show(GridMsg::Size).on_resize(GridMsg::Size).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<GridItem> {
        vec![
            GridItem { id: "dev".into(), label: "Dev".into(), icon: icons::DEV_TOOLS, cells: Cells { x: 9, y: 0, w: 3, h: 8 }, monitor: MonitorSel::Primary },
            GridItem { id: "tasks".into(), label: "Task Land".into(), icon: icons::TASKS, cells: Cells { x: 0, y: 0, w: 6, h: 8 }, monitor: MonitorSel::Primary },
        ]
    }

    #[test]
    fn move_and_resize_snap_without_overlap() {
        let mut g = GridEdit::new(items());
        g.update(GridMsg::Size(Size::new(1200.0, 800.0)));
        // Pega a Task Land no meio e arrasta 2 colunas para a direita.
        g.update(GridMsg::Move(Point::new(300.0, 400.0)));
        g.update(GridMsg::Press);
        g.update(GridMsg::Move(Point::new(500.0, 400.0)));
        assert_eq!(g.update(GridMsg::Release), vec![1]);
        assert_eq!(g.items[1].cells.x, 2);
        // Puxa a borda direita por cima da Dev: a Dev encolhe até 2 colunas.
        let (x, _, w, _) = g.rect(g.items[1].cells, g.gap());
        g.update(GridMsg::Move(Point::new(x + w - 2.0, 400.0)));
        g.update(GridMsg::Press);
        g.update(GridMsg::Move(Point::new(1150.0, 400.0)));
        assert_eq!(g.update(GridMsg::Release), vec![1, 0]);
        assert_eq!((g.items[1].cells.x + g.items[1].cells.w, g.items[0].cells), (10, Cells { x: 10, y: 0, w: 2, h: 8 }));
    }
}
