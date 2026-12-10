//! Modo layout (Win+Shift+G): uma janela por monitor sobre a área de trabalho mostra a grade e as ilhas
//! daquele monitor; arrastar move, bordas redimensionam (encaixe e sem sobrepor, `frog_devland_ui::grid`).
//! Enter/Salvar grava todas as áreas de uma vez; Esc/Cancelar descarta.
use frog_devland_config::{Cells, Island};
use frog_devland_ui::grid::{GridEdit, GridItem, GridMsg};
use frog_devland_ui::{self as ui, Look, icons, kit};
use iced::widget::{Row, Space, Stack, button, container};
use iced::{Alignment, Background, Border, Element, Length, window};
use std::collections::BTreeMap;

/// Uma janela do modo layout (um monitor).
pub struct Overlay {
    /// Editor.
    pub edit: GridEdit,
}

/// Estado do modo layout (existe só enquanto aberto).
#[derive(Default)]
pub struct Layout {
    /// Janelas abertas.
    pub windows: BTreeMap<window::Id, Overlay>,
    /// Áreas iniciais (para saber o que mudou).
    start: BTreeMap<String, Cells>,
}

/// Janela a abrir: id, monitor e a tarefa de abertura.
pub type Open = (window::Id, Option<String>, iced::Task<window::Id>);

/// O que fazer depois de uma mensagem.
pub enum Outcome {
    /// Nada.
    None,
    /// Gravar estas áreas e fechar.
    Save(Vec<(String, [u8; 4])>),
    /// Fechar sem gravar.
    Close,
}

/// Mensagens vindas das janelas do modo layout.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Interação na grade.
    Grid(window::Id, GridMsg),
    /// Salvar.
    Save,
    /// Cancelar.
    Cancel,
}

impl Layout {
    /// Abre com as ilhas desejadas `(ilha, monitor)`: cada monitor que aparece ganha uma janela.
    pub fn open(wanted: &[(Island, Option<String>)], gap: f32) -> (Self, Vec<Open>) {
        let mut devices: BTreeMap<Option<String>, Vec<GridItem>> = BTreeMap::new();
        devices.entry(None).or_default();
        for (s, d) in wanted {
            devices.entry(d.clone()).or_default().push(GridItem::from_island(s));
        }
        let mut me = Self { start: wanted.iter().map(|(s, _)| (s.id.clone(), s.cells())).collect(), ..Self::default() };
        let mut opens = Vec::new();
        for (device, items) in devices {
            let (id, task) = window::open(crate::surfaces::window_settings());
            let mut edit = GridEdit::new(items);
            edit.gap = Some(gap);
            me.windows.insert(id, Overlay { edit });
            opens.push((id, device, task));
        }
        (me, opens)
    }

    /// Aplica uma mensagem.
    pub fn update(&mut self, m: Msg) -> Outcome {
        match m {
            Msg::Grid(wid, g) => {
                let Some(o) = self.windows.get_mut(&wid) else { return Outcome::None };
                // Ilha em `all`: a mesma área vale nas outras telas (inclusive as vizinhas empurradas).
                let changed: Vec<(String, Cells)> = o.edit.update(g).into_iter().map(|i| (o.edit.items[i].id.clone(), o.edit.items[i].cells)).collect();
                for (id, c) in changed {
                    for (_, o) in self.windows.iter_mut().filter(|(w, _)| **w != wid) {
                        for x in o.edit.items.iter_mut().filter(|x| x.id == id) {
                            x.cells = c;
                        }
                    }
                }
                Outcome::None
            }
            Msg::Cancel => Outcome::Close,
            Msg::Save => {
                let mut now: BTreeMap<String, Cells> = BTreeMap::new();
                for o in self.windows.values() {
                    for it in &o.edit.items {
                        now.insert(it.id.clone(), it.cells);
                    }
                }
                let changed: Vec<(String, [u8; 4])> = now.into_iter().filter(|(id, c)| self.start.get(id) != Some(c)).map(|(id, c)| (id, c.arr())).collect();
                if changed.is_empty() { Outcome::Close } else { Outcome::Save(changed) }
            }
        }
    }

    /// Janela do modo layout.
    pub fn view<'a>(&'a self, l: &Look, wid: window::Id) -> Option<Element<'a, Msg>> {
        let o = self.windows.get(&wid)?;
        let grid = o.edit.view(l, true).map(move |g| Msg::Grid(wid, g));
        let (bg, stroke, shadow) = (l.flyout(), l.stroke(), l.shadow(true));
        let bar = Row::new()
            .push(icons::icon(icons::GRID, ui::ICON, l.accent))
            .push(ui::strong(l, "Modo layout"))
            .push(ui::caption(l, "Arraste para mover · puxe as bordas para redimensionar · Enter salva, Esc cancela"))
            .push(Space::new().width(ui::GAP))
            .push(button(container(ui::body(l, "Cancelar")).center(Length::Fill).width(kit::BUTTON_W)).height(ui::CONTROL_H).padding(0).on_press(Msg::Cancel).style(ui::button_subtle(l, false)))
            .push(button(container(ui::body(l, "Salvar").color(l.on_accent)).center(Length::Fill).width(kit::BUTTON_W)).height(ui::CONTROL_H).padding(0).on_press(Msg::Save).style(ui::button_accent(l)))
            .spacing(ui::PAD)
            .align_y(Alignment::Center);
        let pill = container(bar).padding([ui::GAP, ui::PAD + ui::SPACE_XS]).style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { radius: ui::RADIUS_CARD.into(), width: 1.0, color: stroke },
            shadow,
            ..Default::default()
        });
        let toolbar = container(iced::widget::opaque(pill)).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::End).padding(32);
        // A barra só aparece fora do arrasto (não tapa a grade enquanto arrasta perto da base).
        let mut layers: Vec<Element<'a, Msg>> = vec![grid];
        if !o.edit.dragging() {
            layers.push(toolbar.into());
        }
        let root = container(Stack::with_children(layers).width(Length::Fill).height(Length::Fill)).width(Length::Fill).height(Length::Fill);
        let wbg = l.window_bg();
        Some(root.style(move |_| container::Style { background: Some(Background::Color(wbg)), ..Default::default() }).into())
    }
}

/// Cor-chave da guia (vira transparente, `style::set_color_key`): nenhum token do tema usa este tom.
pub const GUIDE_KEY: (u8, u8, u8) = (1, 2, 3);

/// Guia do arrasto de borda de uma ilha: grade e prévia das células por cima de tudo, transparente e sem
/// receber cliques. Existe só entre `WM_ENTERSIZEMOVE` e `WM_EXITSIZEMOVE`.
pub struct Guide {
    /// Janela da guia.
    pub wid: window::Id,
    /// Ilha sendo redimensionada.
    pub island: window::Id,
    /// Área de trabalho do monitor (px de tela).
    pub work: (i32, i32, i32, i32),
    /// Ilhas do mesmo monitor (o item `me` é o arrastado).
    pub items: Vec<GridItem>,
    /// Índice da ilha arrastada em `items`.
    pub me: usize,
    /// Prévia: área da ilha e vizinhas empurradas.
    pub preview: Option<(Cells, Vec<(usize, Cells)>)>,
    /// Último `want` aplicado (repetido = nada a fazer).
    pub want: Option<Cells>,
    /// Espaço entre células (DIPs).
    pub gap: f32,
}

impl Guide {
    /// Atualiza a prévia com as células `want` (já encaixadas).
    pub fn set_want(&mut self, want: Cells) {
        if self.want == Some(want) {
            return;
        }
        self.want = Some(want);
        let me = &self.items[self.me];
        let idx: Vec<usize> = (0..self.items.len()).filter(|&j| j != self.me && me.shares(&self.items[j])).collect();
        let others: Vec<Cells> = idx.iter().map(|&j| self.items[j].cells).collect();
        self.preview = frog_devland_config::grid::push(me.cells, want, &others, frog_devland_ui::grid::MIN_PUSHED)
            .map(|(c, out)| (c, idx.into_iter().zip(out).filter(|(j, c)| self.items[*j].cells != *c).collect()));
    }

    /// A guia: fundo na cor-chave, fios das células, as outras ilhas em contorno e a prévia no destaque.
    /// Só cores opacas (uma cor translúcida sobre a chave apareceria misturada).
    pub fn view<'a>(&'a self, l: &Look) -> Element<'a, Msg> {
        let key = iced::Color::from_rgb8(GUIDE_KEY.0, GUIDE_KEY.1, GUIDE_KEY.2);
        let (line, other, accent) = (opaque(l.stroke(), l.dark), l.text_secondary(), l.accent);
        let other = opaque(other, l.dark);
        let (gap, me) = (self.gap, self.me);
        let body = iced::widget::responsive(move |size| {
            let area = (size.width, size.height);
            let frame = |c: Cells, width: f32, color: iced::Color| {
                let (x, y, w, h) = frog_devland_config::grid::rect(area, gap, c);
                iced::widget::pin(container(Space::new()).width(w).height(h).style(move |_| container::Style {
                    border: Border { radius: 0.0.into(), width, color },
                    ..Default::default()
                }))
                .x(x)
                .y(y)
            };
            let mut layers: Vec<Element<'_, Msg>> = Vec::new();
            for y in 0..frog_devland_config::grid::ROWS {
                for x in 0..frog_devland_config::grid::COLS {
                    layers.push(frame(Cells { x, y, w: 1, h: 1 }, 1.0, line).into());
                }
            }
            let (mine, pushed): (Cells, &[(usize, Cells)]) = self.preview.as_ref().map_or((self.items[me].cells, &[]), |(c, p)| (*c, p.as_slice()));
            for (j, it) in self.items.iter().enumerate().filter(|(j, _)| *j != me) {
                let c = pushed.iter().find(|(k, _)| k == &j).map_or(it.cells, |(_, c)| *c);
                layers.push(frame(c, 2.0, other).into());
            }
            layers.push(frame(mine, 3.0, accent).into());
            Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
        });
        container(body).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(key)), ..Default::default() }).into()
    }
}

/// `c` composta sobre o fundo da janela (escuro/claro), sem transparência.
fn opaque(c: iced::Color, dark: bool) -> iced::Color {
    let bg = if dark { 0.13 } else { 0.95 };
    let mix = |v: f32| v * c.a + bg * (1.0 - c.a);
    iced::Color::from_rgb(mix(c.r), mix(c.g), mix(c.b))
}
