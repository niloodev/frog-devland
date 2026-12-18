//! Bordas que esmaecem em volta do chat, sem mensagem: a cada redesenho o widget lê a posição da rolagem do
//! `scrollable` de dentro (por uma operação do iced) e pinta as faixas só do lado com conversa escondida.
//! Sem `on_scroll`: uma mensagem por pedaço de resposta refaria todas as ilhas.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, overlay, renderer};
use iced::{Background, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse, window};

/// O chat com as bordas que esmaecem.
pub struct Edges<'a, M> {
    content: Element<'a, M>,
    color: Color,
    line: Color,
    height: f32,
    inset: f32,
}

impl<'a, M> Edges<'a, M> {
    /// `color` = a cor da ilha (a faixa vai dela para transparente); `line` = o fio usado quando a ilha é
    /// translúcida (Mica/Acrylic: um gradiente pintaria tinta sobre o vidro); `inset` = a barra de rolagem.
    pub fn new(content: impl Into<Element<'a, M>>, color: Color, line: Color, height: f32, inset: f32) -> Self {
        Edges { content: content.into(), color, line, height, inset }
    }
}

/// Há conversa escondida (em cima, embaixo).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Hidden(bool, bool);

/// O que sobra fora da vista: `scrolled` é o deslocamento visível a partir do topo (já com a âncora embaixo
/// aplicada); meio pixel de folga para o arredondamento.
fn hidden(view: f32, content: f32, scrolled: f32) -> Hidden {
    Hidden(scrolled > 0.5, content - view - scrolled > 0.5)
}

/// Acha o 1º `scrollable` e diz se sobra conteúdo acima e abaixo da área visível.
struct Probe(Option<Hidden>);

impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.0.is_none() {
            operate(self);
        }
    }

    fn scrollable(&mut self, _id: Option<&widget::Id>, bounds: Rectangle, content: Rectangle, translation: Vector, _state: &mut dyn widget::operation::Scrollable) {
        if self.0.is_none() {
            self.0 = Some(hidden(bounds.height, content.height, translation.y));
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Edges<'_, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Hidden>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Hidden::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let mut probe = Probe(None);
            self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut probe);
            let now = probe.0.unwrap_or_default();
            // O `draw` deste mesmo quadro já lê o valor novo: sem pedir outro redesenho.
            *tree.state.downcast_mut::<Hidden>() = now;
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        let Hidden(top, bottom) = *tree.state.downcast_ref::<Hidden>();
        if !top && !bottom {
            return;
        }
        let b = layout.bounds();
        let w = (b.width - self.inset).max(0.0);
        let rect = |y: f32, h: f32| renderer::Quad { bounds: Rectangle { x: b.x, y, width: w, height: h }, ..renderer::Quad::default() };
        // Ilha translúcida (Mica/Acrylic): um fio de 1 px do lado escondido; sólida, a faixa que esmaece.
        let mut quads: Vec<(renderer::Quad, Background)> = Vec::with_capacity(2);
        if self.color.a < 0.99 {
            if top {
                quads.push((rect(b.y, 1.0), Background::Color(self.line)));
            }
            if bottom {
                quads.push((rect(b.y + b.height - 1.0, 1.0), Background::Color(self.line)));
            }
        } else {
            let h = self.height.min(b.height / 2.0);
            let clear = Color { a: 0.0, ..self.color };
            // Ângulo 0: o gradiente vai de baixo (parada 0) para cima (parada 1).
            let g = |bottom_solid: bool| {
                let g = iced::gradient::Linear::new(iced::Radians(0.0));
                let g = if bottom_solid { g.add_stop(0.0, self.color).add_stop(1.0, clear) } else { g.add_stop(0.0, clear).add_stop(1.0, self.color) };
                Background::Gradient(g.into())
            };
            if top {
                quads.push((rect(b.y, h), g(false)));
            }
            if bottom {
                quads.push((rect(b.y + b.height - h, h), g(true)));
            }
        }
        use iced::advanced::Renderer as _;
        // Numa camada por cima: o `scrollable` desenha a conversa numa camada própria, que cobriria as faixas.
        renderer.with_layer(b, |renderer| {
            for (q, bg) in quads {
                renderer.fill_quad(q, bg);
            }
        });
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Edges<'a, M>> for Element<'a, M> {
    fn from(e: Edges<'a, M>) -> Self {
        Element::new(e)
    }
}

#[cfg(test)]
mod tests {
    use super::{Hidden, hidden};

    #[test]
    fn mede_o_que_sobra_em_cima_e_embaixo() {
        assert_eq!(hidden(300.0, 200.0, 0.0), Hidden(false, false), "cabe: sem faixa");
        assert_eq!(hidden(300.0, 900.0, 600.0), Hidden(true, false), "ancorado embaixo: só em cima");
        assert_eq!(hidden(300.0, 900.0, 250.0), Hidden(true, true), "no meio: os dois lados");
        assert_eq!(hidden(300.0, 900.0, 0.0), Hidden(false, true), "no topo: só embaixo");
        assert_eq!(hidden(300.0, 900.0, 599.8), Hidden(true, false), "arredondamento não acende a faixa de baixo");
    }
}
