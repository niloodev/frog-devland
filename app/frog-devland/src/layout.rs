//! Mover e redimensionar ilhas pela grade: arrasto de uma borda (a grade aparece enquanto o botão está
//! apertado) e modo layout (Win+Shift+G). Os dois usam o mesmo [`Editor`] e a mesma janela nativa
//! (`frog_devland_win::overlay`): as ilhas ficam paradas e só vão para o lugar da prévia ao confirmar.
use frog_devland_config::grid::{COLS, MIN_PUSHED, ROWS, push};
use frog_devland_config::{Cells, Island, MonitorSel};
use frog_devland_i18n::t;
use frog_devland_ui::{self as ui, Look};
use frog_devland_win::monitors::{self, Grid};
use frog_devland_win::overlay::{self, Cursor, Input, Label, Rect, Reply, Rgba, Scene, Shape};
use frog_devland_win::style::{EDGE_BOTTOM, EDGE_LEFT, EDGE_RIGHT, EDGE_TOP};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, PoisonError};

/// Áreas que mudaram: `(id da ilha, [x, y, w, h])`.
pub type Areas = Vec<(String, [u8; 4])>;

/// Quanto o mouse anda (px) até um aperto virar arrasto.
const THRESHOLD: i32 = 3;

/// Uma ilha no editor.
#[derive(Debug, Clone, PartialEq)]
struct Item {
    id: String,
    label: &'static str,
    cells: Cells,
    monitor: MonitorSel,
}

impl Item {
    fn new(s: &Island) -> Self {
        let label = match s.module.as_str() {
            "tasks" => "Task Land",
            "nilo" => "Dev",
            "claude" => "Claude Land",
            "swamp" => "Swamp Land",
            _ => t!("Ilha", "Island"),
        };
        Self { id: s.id.clone(), label, cells: s.cells(), monitor: s.monitor }
    }

    /// Pode dividir monitor com `o` (colidir).
    fn shares(&self, o: &Self) -> bool {
        !matches!((self.monitor, o.monitor), (MonitorSel::Primary, MonitorSel::Secondary) | (MonitorSel::Secondary, MonitorSel::Primary))
    }
}

/// Arrasto em curso.
#[derive(Debug, Clone, PartialEq)]
struct Drag {
    i: usize,
    /// Bordas puxadas (`EDGE_*`); 0 = movendo.
    edges: usize,
    /// Onde apertou.
    from: (i32, i32),
    /// Passou do limiar.
    moved: bool,
    /// Prévia: a ilha e as vizinhas empurradas.
    to: Cells,
    pushed: Vec<(usize, Cells)>,
}

/// Um monitor e as suas ilhas. Coordenadas em px da janela da grade (origem = canto da área de trabalho).
#[derive(Debug, Clone)]
struct Editor {
    size: (i32, i32),
    dpi: u32,
    grid: Grid,
    items: Vec<Item>,
    /// Ilhas de outros monitores que podem colidir com as daqui (uma delas em "todos").
    away: Vec<Item>,
    drag: Option<Drag>,
}

impl Editor {
    fn new(work: Rect, dpi: u32, grid: Grid, items: Vec<Item>, away: Vec<Item>) -> Self {
        Self { size: (work.2 - work.0, work.3 - work.1), dpi, grid, items, away, drag: None }
    }

    fn area(&self) -> Rect {
        (0, 0, self.size.0, self.size.1)
    }

    /// Retângulo das células: a mesma conta que posiciona a ilha.
    fn rect(&self, c: Cells) -> Rect {
        monitors::cell_tuple(self.area(), self.dpi, self.grid, (c.x, c.y, c.w, c.h))
    }

    /// DIPs → px.
    fn px(&self, dip: i32) -> i32 {
        (i64::from(dip) * i64::from(self.dpi) / 96) as i32
    }

    /// Ilha e bordas sob o ponto (0 = meio). Bordas encostadas na borda da grade não puxam.
    fn hit(&self, (x, y): (i32, i32)) -> Option<(usize, usize)> {
        let band = self.px(10);
        self.items.iter().enumerate().rev().find_map(|(i, it)| {
            let (l, t, r, b) = self.rect(it.cells);
            let out = band / 2;
            if x < l - out || x >= r + out || y < t - out || y >= b + out {
                return None;
            }
            let near = |on: bool, e: usize| if on { e } else { 0 };
            let e = near(x < l + band, EDGE_LEFT) | near(x >= r - band, EDGE_RIGHT) | near(y < t + band, EDGE_TOP) | near(y >= b - band, EDGE_BOTTOM);
            Some((i, e & crate::surfaces::edges(it.cells)))
        })
    }

    /// Começa um arrasto da ilha `i` (`edges` = 0 move).
    fn grab(&mut self, i: usize, edges: usize, from: (i32, i32)) {
        self.drag = Some(Drag { i, edges, from, moved: false, to: self.items[i].cells, pushed: Vec::new() });
    }

    /// Mouse em `p`; `true` = a prévia mudou.
    fn drag_to(&mut self, p: (i32, i32)) -> bool {
        let Some(mut d) = self.drag.take() else { return false };
        let (dx, dy) = (p.0 - d.from.0, p.1 - d.from.1);
        let first = !d.moved && (dx.abs() > THRESHOLD || dy.abs() > THRESHOLD);
        d.moved |= first;
        let before = (d.to, d.pushed.clone());
        if d.moved {
            (d.to, d.pushed) = if d.edges == 0 { (self.moved(d.i, dx, dy), Vec::new()) } else { self.sized(d.i, d.edges, dx, dy) };
        }
        let changed = first || before != (d.to, d.pushed.clone());
        self.drag = Some(d);
        changed
    }

    /// Ilha `i` deslocada: o canto vai para a célula mais próxima, sem sair da grade.
    fn moved(&self, i: usize, dx: i32, dy: i32) -> Cells {
        let c = self.items[i].cells;
        let (l, t, r, b) = self.rect(c);
        let (x, y, ..) = monitors::snap_tuple(self.area(), self.dpi, self.grid, (l + dx, t + dy, r + dx, b + dy));
        Cells { x: x.min(COLS - c.w), y: y.min(ROWS - c.h), ..c }
    }

    /// Ilha `i` com as bordas `edges` deslocadas: cada uma vai para a linha da grade mais próxima, empurrando
    /// as vizinhas até o mínimo delas.
    fn sized(&self, i: usize, edges: usize, dx: i32, dy: i32) -> (Cells, Vec<(usize, Cells)>) {
        let me = &self.items[i];
        let c = me.cells;
        let (l, t, r, b) = self.rect(c);
        let by = |e: usize, d: i32| if edges & e != 0 { d } else { 0 };
        let (x, y, w, h) = monitors::snap_tuple(self.area(), self.dpi, self.grid, (l + by(EDGE_LEFT, dx), t + by(EDGE_TOP, dy), r + by(EDGE_RIGHT, dx), b + by(EDGE_BOTTOM, dy)));
        let (mut x0, mut y0, mut x1, mut y1) = (c.x, c.y, c.x + c.w, c.y + c.h);
        if edges & EDGE_LEFT != 0 {
            x0 = x.min(x1 - 1);
        }
        if edges & EDGE_RIGHT != 0 {
            x1 = (x + w).max(x0 + 1);
        }
        if edges & EDGE_TOP != 0 {
            y0 = y.min(y1 - 1);
        }
        if edges & EDGE_BOTTOM != 0 {
            y1 = (y + h).max(y0 + 1);
        }
        let want = Cells { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
        let idx: Vec<usize> = (0..self.items.len()).filter(|&j| j != i && me.shares(&self.items[j])).collect();
        let others: Vec<Cells> = idx.iter().map(|&j| self.items[j].cells).collect();
        // As de outros monitores não são empurradas (não se veem daqui): a prévia não entra nelas.
        match push(c, want, &others, MIN_PUSHED) {
            Some((to, out)) if !self.hits_away(i, to) => (to, idx.into_iter().zip(out).filter(|(j, c)| self.items[*j].cells != *c).collect()),
            _ => (c, Vec::new()),
        }
    }

    /// `c` colide com uma ilha de outro monitor.
    fn hits_away(&self, i: usize, c: Cells) -> bool {
        self.away.iter().any(|o| self.items[i].shares(o) && o.cells.overlaps(c))
    }

    fn conflicts(&self, i: usize, c: Cells) -> bool {
        let me = &self.items[i];
        self.hits_away(i, c) || self.items.iter().enumerate().any(|(j, o)| j != i && me.shares(o) && o.cells.overlaps(c))
    }

    /// Solta: aplica a prévia, se valer; devolve o que mudou.
    fn release(&mut self) -> Areas {
        let Some(d) = self.drag.take().filter(|d| d.moved) else { return Vec::new() };
        if d.edges == 0 && self.conflicts(d.i, d.to) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (j, c) in std::iter::once((d.i, d.to)).chain(d.pushed) {
            if self.items[j].cells != c {
                self.items[j].cells = c;
                out.push((self.items[j].id.clone(), c.arr()));
            }
        }
        out
    }

    fn cursor(&self, p: (i32, i32)) -> Cursor {
        let edges = match (&self.drag, self.hit(p)) {
            (Some(d), _) => Some(d.edges),
            (None, hit) => hit.map(|(_, e)| e),
        };
        edges.map_or(Cursor::Arrow, edge_cursor)
    }

    /// Cena: células discretas, ilhas em contorno e a prévia no destaque.
    fn scene(&self, l: &Look, cursor: Cursor) -> Scene {
        let ink = |a: u8| if l.dark { [255, 255, 255, a] } else { [0, 0, 0, a] };
        let veil = if l.dark { [16, 16, 16, 150] } else { [243, 243, 243, 170] };
        let radius = self.px(ui::RADIUS_CARD as i32);
        let mut s = Scene { veil, cursor, ..Scene::default() };
        for y in 0..ROWS {
            for x in 0..COLS {
                s.pieces.push(Shape { rect: self.rect(Cells { x, y, w: 1, h: 1 }), radius, fill: ink(10), border: ink(38), width: self.px(1).max(1) }.into());
            }
        }
        let drag = self.drag.as_ref().filter(|d| d.moved);
        let cells = |j: usize| match drag {
            Some(d) if d.i == j => d.to,
            Some(d) => d.pushed.iter().find(|(k, _)| *k == j).map_or(self.items[j].cells, |(_, c)| *c),
            None => self.items[j].cells,
        };
        // A arrastada por último: por cima das outras.
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by_key(|&j| drag.is_some_and(|d| d.i == j));
        for j in order {
            let on = drag.is_some_and(|d| d.i == j);
            let c = cells(j);
            let bad = on && drag.is_some_and(|d| d.edges == 0) && self.conflicts(j, c);
            let tone = if bad { l.critical() } else { l.accent };
            let (fill, border, width) = if on { (rgba(tone, 0.34), rgba(tone, 1.0), 3) } else { (if l.dark { [44, 44, 44, 215] } else { [255, 255, 255, 225] }, ink(130), 1) };
            let rect = self.rect(c);
            s.pieces.push(Shape { rect, radius, fill, border, width: self.px(width).max(1) }.into());
            // Encoberta pela arrastada: sem nome, para não embolar com o aviso.
            if !on && drag.is_some_and(|d| c.overlaps(d.to)) {
                continue;
            }
            let sub = match bad {
                true if rect.2 - rect.0 < self.px(160) => t!("Ocupado", "Taken").to_owned(),
                true => t!("Já tem uma ilha aqui", "Island already here").to_owned(),
                false => format!("{} × {}", c.w, c.h),
            };
            self.title(&mut s, rect, self.items[j].label, sub, if on { l.text() } else { l.text_secondary() });
        }
        s
    }

    /// Nome e 2ª linha (tamanho ou aviso) no meio da ilha.
    fn title(&self, s: &mut Scene, (l, t, r, b): Rect, name: &str, sub: String, color: iced::Color) {
        let (l, r) = (l + self.px(4), r - self.px(4));
        let (big, small) = (self.px(28), self.px(20));
        let mid = t + (b - t - big - small) / 2;
        s.pieces.push(Label { rect: (l, mid, r, mid + big), text: name.to_owned(), size: self.px(ui::SUBTITLE.0 as i32), strong: true, color: rgba(iced::Color { a: 1.0, ..color }, 1.0) }.into());
        s.pieces.push(Label { rect: (l, mid + big, r, mid + big + small), text: sub, size: self.px(ui::BODY.0 as i32), strong: false, color: rgba(color, 1.0) }.into());
    }
}

fn edge_cursor(e: usize) -> Cursor {
    let (h, v) = (e & (EDGE_LEFT | EDGE_RIGHT), e & (EDGE_TOP | EDGE_BOTTOM));
    match (h, v) {
        (0, 0) => Cursor::Move,
        (_, 0) => Cursor::Horizontal,
        (0, _) => Cursor::Vertical,
        (EDGE_LEFT, EDGE_TOP) | (EDGE_RIGHT, EDGE_BOTTOM) => Cursor::DiagonalDown,
        _ => Cursor::DiagonalUp,
    }
}

/// Cor do tema com a opacidade multiplicada por `k`.
fn rgba(c: iced::Color, k: f32) -> Rgba {
    let mut v = c.into_rgba8();
    v[3] = (f32::from(v[3]) * k).round() as u8;
    v
}

/// O que o arrasto precisa saber das ilhas, refeito sempre que algo muda ([`set_world`]): a borda apertada é
/// resolvida no wndproc, sem esperar o iced.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    /// Tema.
    pub look: Look,
    /// Grade.
    pub grid: Grid,
    /// Ilhas à vista e o monitor de cada uma (`None` = principal).
    pub islands: Vec<(Island, Option<String>)>,
    /// Janela → (ilha, monitor).
    pub windows: HashMap<isize, (String, Option<String>)>,
}

type Sink = Box<dyn Fn(Areas) + Send>;
static WORLD: Mutex<Option<World>> = Mutex::new(None);
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// Retrato atual das ilhas. Mudou com um arrasto ou o modo layout aberto (config editada, ilha fechada): fecha,
/// para não gravar áreas pensadas para o retrato anterior.
pub fn set_world(w: World) {
    let old = WORLD.lock().unwrap_or_else(PoisonError::into_inner).replace(w.clone());
    if old.as_ref() != Some(&w) && overlay::active() {
        overlay::stop();
    }
}

/// Quem recebe as áreas novas (soltar a borda, Salvar) e liga o arrasto das bordas.
pub fn listen(f: impl Fn(Areas) + Send + 'static) {
    *SINK.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(f));
    frog_devland_win::style::on_edge_press(|h, edges, at| {
        if let Err(e) = edge_press(h, edges, at) {
            crate::applog::write("erro", &format!("arrasto da borda: {e}"));
        }
    });
}

fn send(a: Areas) {
    if !a.is_empty()
        && let Some(f) = SINK.lock().unwrap_or_else(PoisonError::into_inner).as_ref()
    {
        f(a);
    }
}

fn world() -> Option<World> {
    WORLD.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

impl World {
    /// Área de trabalho (tela) e editor do monitor `device`.
    fn editor(&self, device: &Option<String>) -> Option<(Rect, Editor)> {
        let (work, dpi) = monitors::work_dpi(device.as_deref())?;
        let items: Vec<Item> = self.islands.iter().filter(|(_, d)| d == device).map(|(s, _)| Item::new(s)).collect();
        let away = self.islands.iter().map(|(s, _)| Item::new(s)).filter(|a| items.iter().all(|it| it.id != a.id)).collect();
        Some((work, Editor::new(work, dpi, self.grid, items, away)))
    }
}

/// Borda `edges` da janela `h` apertada em `at` (tela): a janela da grade assume o mouse até soltar.
fn edge_press(h: isize, edges: usize, at: (i32, i32)) -> Result<(), String> {
    let Some(w) = world() else { return Ok(()) };
    let Some((id, device)) = w.windows.get(&h).cloned() else { return Ok(()) };
    let Some((work, mut ed)) = w.editor(&device) else { return Ok(()) };
    let Some(i) = ed.items.iter().position(|it| it.id == id) else { return Ok(()) };
    ed.grab(i, edges, (at.0 - work.0, at.1 - work.1));
    let cursor = edge_cursor(edges);
    overlay::start_drag(
        work,
        Box::new(move |_, input| match input {
            Input::Move(x, y) if ed.drag_to((x, y)) => Reply::Show(vec![(0, ed.scene(&w.look, cursor))]),
            Input::Move(..) | Input::Press(..) | Input::Confirm => Reply::Keep(cursor),
            Input::Release(x, y) => {
                ed.drag_to((x, y));
                send(ed.release());
                Reply::Done
            }
            Input::Cancel | Input::Lost => Reply::Done,
        }),
    )
    .map_err(|e| e.to_string())
}

/// Abre o modo layout (ou fecha, descartando).
pub fn toggle() -> Result<(), String> {
    if overlay::active() {
        overlay::stop();
        return Ok(());
    }
    let Some(w) = world() else { return Ok(()) };
    let mut devices: Vec<Option<String>> = vec![None];
    for (_, d) in &w.islands {
        if !devices.contains(d) {
            devices.push(d.clone());
        }
    }
    let (works, boards): (Vec<Rect>, Vec<Editor>) = devices.iter().filter_map(|d| w.editor(d)).unzip();
    let mut s = Session { look: w.look, start: w.islands.iter().map(|(s, _)| (s.id.clone(), s.cells())).collect(), boards, hover: None, pressed: None };
    let scenes = works.into_iter().enumerate().map(|(i, r)| (r, s.scene(i, Cursor::Arrow))).collect();
    overlay::start_editor(scenes, Box::new(move |i, input| s.input(i, input))).map_err(|e| e.to_string())
}

/// Botões da barra do modo layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Cancel,
    Save,
}

/// Modo layout aberto: um editor por monitor.
struct Session {
    look: Look,
    start: BTreeMap<String, Cells>,
    boards: Vec<Editor>,
    hover: Option<(usize, Button)>,
    pressed: Option<(usize, Button)>,
}


impl Session {
    /// Barra embaixo, no centro: caixa, texto, Cancelar e Salvar. Em monitor estreito a dica sai (largura 0).
    fn bar(&self, i: usize) -> (Rect, Rect, Rect, Rect) {
        let b = &self.boards[i];
        let (pad, bw, bh) = (b.px(12), b.px(112), b.px(32));
        let fits = b.size.0 >= b.px(380) + 2 * bw + 8 * pad;
        let text = if fits { b.px(380) + pad } else { 0 };
        let (w, h) = (text + 2 * bw + 3 * pad, bh + 2 * pad);
        let (l, t) = ((b.size.0 - w) / 2, b.size.1 - h - b.px(32));
        let save = (l + w - pad - bw, t + pad, l + w - pad, t + pad + bh);
        let cancel = (save.0 - pad - bw, save.1, save.0 - pad, save.3);
        ((l, t, l + w, t + h), (l + pad, t + pad, cancel.0 - pad, t + pad + bh), cancel, save)
    }

    /// Botão sob o ponto; `Some(None)` = na barra, fora dos botões.
    fn over_bar(&self, i: usize, (x, y): (i32, i32)) -> Option<Option<Button>> {
        let inside = |r: Rect| x >= r.0 && x < r.2 && y >= r.1 && y < r.3;
        let (all, _, cancel, save) = self.bar(i);
        if inside(cancel) {
            Some(Some(Button::Cancel))
        } else if inside(save) {
            Some(Some(Button::Save))
        } else {
            inside(all).then_some(None)
        }
    }

    fn scene(&self, i: usize, cursor: Cursor) -> Scene {
        let (l, b) = (&self.look, &self.boards[i]);
        let mut s = b.scene(l, cursor);
        // A barra sai durante o arrasto (não tapa a grade).
        if b.drag.as_ref().is_some_and(|d| d.moved) {
            return s;
        }
        let (all, text, cancel, save) = self.bar(i);
        let radius = b.px(ui::RADIUS_CONTROL as i32);
        let on = |x: Button| self.hover == Some((i, x));
        let ink = |a: u8| if l.dark { [255, 255, 255, a] } else { [0, 0, 0, a] };
        s.pieces.push(Shape { rect: all, radius: b.px(ui::RADIUS_CARD as i32), fill: rgba(l.flyout(), 1.0), border: ink(40), width: b.px(1).max(1) }.into());
        s.pieces.push(Shape { rect: cancel, radius, fill: ink(if on(Button::Cancel) { 30 } else { 16 }), border: ink(24), width: b.px(1).max(1) }.into());
        s.pieces.push(Shape { rect: save, radius, fill: rgba(l.accent, if on(Button::Save) { 0.88 } else { 1.0 }), border: [0; 4], width: 0 }.into());
        let label = |rect: Rect, t: &str, c: iced::Color| Label { rect, text: t.to_owned(), size: b.px(ui::BODY.0 as i32), strong: false, color: rgba(c, 1.0) };
        if text.2 > text.0 {
            s.pieces.push(label(text, t!("Arraste para mover, puxe as bordas para redimensionar", "Drag to move, pull the edges to resize"), l.text_secondary()).into());
        }
        s.pieces.push(label(cancel, t!("Cancelar (Esc)", "Cancel (Esc)"), l.text()).into());
        s.pieces.push(label(save, t!("Salvar (Enter)", "Save (Enter)"), l.on_accent).into());
        s
    }

    fn show(&self, i: usize, cursor: Cursor) -> Reply {
        Reply::Show(vec![(i, self.scene(i, cursor))])
    }

    fn save(&self) -> Reply {
        let mut now: BTreeMap<&String, Cells> = BTreeMap::new();
        for it in self.boards.iter().flat_map(|b| &b.items) {
            now.insert(&it.id, it.cells);
        }
        send(now.into_iter().filter(|(id, c)| self.start.get(*id) != Some(c)).map(|(id, c)| (id.clone(), c.arr())).collect());
        Reply::Done
    }

    fn input(&mut self, i: usize, input: Input) -> Reply {
        match input {
            Input::Move(x, y) => {
                if self.boards[i].drag.is_some() {
                    let changed = self.boards[i].drag_to((x, y));
                    let c = self.boards[i].cursor((x, y));
                    return if changed { self.show(i, c) } else { Reply::Keep(c) };
                }
                let bar = self.over_bar(i, (x, y));
                let cursor = match bar {
                    Some(Some(_)) => Cursor::Hand,
                    Some(None) => Cursor::Arrow,
                    None => self.boards[i].cursor((x, y)),
                };
                let hover = bar.flatten().map(|b| (i, b));
                if hover == self.hover {
                    return Reply::Keep(cursor);
                }
                self.hover = hover;
                self.show(i, cursor)
            }
            Input::Press(x, y) => {
                match self.over_bar(i, (x, y)) {
                    Some(b) => self.pressed = b.map(|b| (i, b)),
                    None => {
                        if let Some((j, edges)) = self.boards[i].hit((x, y)) {
                            self.boards[i].grab(j, edges, (x, y));
                        }
                    }
                }
                Reply::Keep(self.boards[i].cursor((x, y)))
            }
            Input::Release(x, y) => {
                if let Some(p) = self.pressed.take() {
                    return match self.over_bar(i, (x, y)).flatten() {
                        Some(b) if (i, b) == p => {
                            if b == Button::Save { self.save() } else { Reply::Done }
                        }
                        _ => Reply::Keep(Cursor::Arrow),
                    };
                }
                self.boards[i].drag_to((x, y));
                let changed = self.boards[i].release();
                // Ilha em "todos os monitores": a mesma área vale nas outras telas.
                for (id, a) in &changed {
                    for it in self.boards.iter_mut().flat_map(|b| b.items.iter_mut().chain(&mut b.away)).filter(|it| &it.id == id) {
                        it.cells = Cells::from_arr(*a);
                    }
                }
                let cursor = self.boards[i].cursor((x, y));
                let mut all = vec![(i, self.scene(i, cursor))];
                if !changed.is_empty() {
                    all.extend((0..self.boards.len()).filter(|j| *j != i).map(|j| (j, self.scene(j, Cursor::Arrow))));
                }
                Reply::Show(all)
            }
            Input::Lost => {
                self.pressed = None;
                if self.boards[i].drag.take().is_some() { self.show(i, Cursor::Arrow) } else { Reply::Keep(Cursor::Arrow) }
            }
            // Esc no meio de um arrasto desfaz só o arrasto.
            Input::Cancel if self.boards.iter().any(|b| b.drag.is_some()) => {
                self.boards.iter_mut().for_each(|b| b.drag = None);
                Reply::Show((0..self.boards.len()).map(|j| (j, self.scene(j, Cursor::Arrow))).collect())
            }
            Input::Cancel => Reply::Done,
            Input::Confirm => self.save(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV: Cells = Cells { x: 0, y: 0, w: 4, h: 4 };
    const TASKS: Cells = Cells { x: 4, y: 0, w: 8, h: 3 };

    fn editor() -> Editor {
        let item = |id: &str, cells| Item { id: id.into(), label: "Ilha", cells, monitor: MonitorSel::Primary };
        Editor::new((-1920, 0, 0, 1032), 96, Grid { cols: COLS, rows: ROWS, gap: 16 }, vec![item("dev", DEV), item("tasks", TASKS)], Vec::new())
    }

    #[test]
    fn islands_of_other_monitors_count() {
        // Dev em todos os monitores; noutro há uma ilha que daqui não se vê.
        let mut e = editor();
        e.items.truncate(1);
        e.items[0].monitor = MonitorSel::All;
        e.away = vec![Item { id: "outra".into(), label: "Ilha", cells: TASKS, monitor: MonitorSel::Secondary }];
        assert!(drag(&mut e, 0, EDGE_RIGHT, 165, 0).is_empty() && drag(&mut e, 0, 0, 640, 0).is_empty());
        assert_eq!(drag(&mut e, 0, EDGE_BOTTOM, 0, 130).len(), 1);
    }

    fn drag(e: &mut Editor, i: usize, edges: usize, dx: i32, dy: i32) -> Areas {
        e.grab(i, edges, (500, 200));
        e.drag_to((500 + dx, 200 + dy));
        e.release()
    }

    #[test]
    fn click_is_not_a_drag() {
        let mut e = editor();
        e.grab(0, EDGE_RIGHT, (634, 100));
        assert!(!e.drag_to((636, 101)), "abaixo do limiar a grade nem aparece");
        assert!(e.release().is_empty());
    }

    #[test]
    fn edge_goes_to_the_nearest_line() {
        // Passo de uma coluna ≈ 159 px: até a metade fica, depois pula.
        assert!(drag(&mut editor(), 0, EDGE_RIGHT, 70, 0).is_empty());
        assert_eq!(drag(&mut editor(), 0, EDGE_RIGHT, 90, 0), [("dev".to_owned(), [0, 0, 5, 4]), ("tasks".to_owned(), [5, 0, 7, 3])]);
        assert_eq!(drag(&mut editor(), 0, EDGE_RIGHT, 5000, 0)[0].1, [0, 0, 10, 4], "a vizinha guarda 2 colunas");
        assert_eq!(drag(&mut editor(), 0, EDGE_RIGHT, -5000, 0), [("dev".to_owned(), [0, 0, 1, 4])], "no mínimo 1 coluna");
        assert_eq!(drag(&mut editor(), 0, EDGE_BOTTOM, 0, 130), [("dev".to_owned(), [0, 0, 4, 5])]);
        assert_eq!(drag(&mut editor(), 1, EDGE_LEFT | EDGE_BOTTOM, 160, 130), [("tasks".to_owned(), [5, 0, 7, 4])], "canto");
    }

    #[test]
    fn move_keeps_size_and_refuses_overlap() {
        assert_eq!(drag(&mut editor(), 0, 0, 10, 400), [("dev".to_owned(), [0, 3, 4, 4])]);
        assert_eq!(drag(&mut editor(), 0, 0, 10, 5000), [("dev".to_owned(), [0, 4, 4, 4])], "não sai da grade");
        assert!(drag(&mut editor(), 0, 0, 300, 0).is_empty(), "em cima da outra não vale");
    }

    #[test]
    fn preview_is_where_the_island_lands() {
        let mut e = editor();
        e.grab(0, EDGE_RIGHT, (634, 100));
        assert!(e.drag_to((800, 100)));
        let shown = e.rect(e.drag.as_ref().unwrap().to);
        let a = e.release()[0].1;
        let work = (-1920, 0, 0, 1032);
        let (l, t, r, b) = monitors::cell_tuple(work, 96, e.grid, (a[0], a[1], a[2], a[3]));
        assert_eq!((l + 1920, t, r + 1920, b), shown);
    }

    #[test]
    fn hit_finds_edges() {
        let e = editor();
        assert_eq!(e.hit((300, 200)), Some((0, 0)));
        assert_eq!(e.hit((632, 200)), Some((0, EDGE_RIGHT)));
        assert_eq!(e.hit((632, 504)), Some((0, EDGE_RIGHT | EDGE_BOTTOM)));
        assert_eq!(e.hit((17, 200)), Some((0, 0)), "borda da tela não puxa: move");
        assert_eq!(e.hit((1000, 900)), None);
    }
}
