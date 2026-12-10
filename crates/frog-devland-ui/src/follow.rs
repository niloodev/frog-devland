//! Camada que segue o cursor (fantasma do arrasto) sem mensagem: o movimento só pede redesenho, sem
//! `update`/`view` (que no daemon refaz a view de todas as janelas a cada pixel).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, mouse};

/// Ver [`follow`].
pub struct Follow<'a, M> {
    content: Element<'a, M>,
    grab: Vector,
    at: Point,
}

/// `content` desenhado com o canto em `cursor − grab`; sem cursor na janela, em `at` (coordenadas da área).
pub fn follow<'a, M>(content: impl Into<Element<'a, M>>, grab: Vector, at: Point) -> Follow<'a, M> {
    Follow { content: content.into(), grab, at }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Follow<'_, M> {
    fn tag(&self) -> widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let max = limits.max();
        let node = self.content.as_widget_mut().layout(tree, renderer, &layout::Limits::new(Size::ZERO, max));
        layout::Node::with_children(max, vec![node])
    }

    fn update(&mut self, _: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &iced::Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        if let Event::Mouse(mouse::Event::CursorMoved { .. }) = event {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut iced::Renderer, theme: &iced::Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds();
        let p = cursor.position().map_or(Point::new(b.x + self.at.x, b.y + self.at.y), |p| p - self.grab);
        let Some(child) = layout.children().next() else { return };
        let size = child.bounds().size();
        let shift = Vector::new(p.x - b.x, p.y - b.y);
        use iced::advanced::Renderer as _;
        renderer.with_layer(Rectangle::new(p, size).expand(2.0), |r| {
            r.with_translation(shift, |r| {
                self.content.as_widget().draw(tree, r, theme, style, child, mouse::Cursor::Unavailable, viewport);
            });
        });
    }
}

impl<'a, M: 'a> From<Follow<'a, M>> for Element<'a, M> {
    fn from(f: Follow<'a, M>) -> Self {
        Element::new(f)
    }
}
