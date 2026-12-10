//! Rolagem suave na janela inteira: cada "dente" da roda vira alguns quadros de rolagem em pixels (só
//! redesenho, sem mensagem/`view`). Se nada rolou na vertical, tenta na horizontal (quadro da Task Land).

use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::{Element, Event, Length, Rectangle, Size, Vector, mouse, window};

/// Pixels por linha da roda (o mesmo do `scrollable` do iced).
const LINE: f32 = 60.0;
/// Constante de tempo da desaceleração (s): ~95% do caminho em 3τ.
const TAU: f32 = 0.045;
/// Virou horizontal: fica assim até a roda parar por este tempo (o `scrollable` que está rolando engole
/// eventos verticais durante a "transação" e o recurso deixaria de disparar a partir do 2º quadro).
const SIDE_HOLD: Duration = Duration::from_millis(400);

/// Ver [`smooth`].
pub struct Smooth<'a, M> {
    content: Element<'a, M>,
}

/// Envolve a raiz de uma janela.
pub fn smooth<'a, M>(content: impl Into<Element<'a, M>>) -> Smooth<'a, M> {
    Smooth { content: content.into() }
}

#[derive(Default)]
struct State {
    pending: Vector,
    last: Option<Instant>,
    side_until: Option<Instant>,
}

impl<'a, M> Smooth<'a, M> {
    /// Entrega `d` (px) como roda; se ninguém consumiu um movimento só vertical, repete na horizontal.
    #[allow(clippy::too_many_arguments)]
    fn wheel(&mut self, tree: &mut Tree, d: Vector, now: Instant, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &iced::Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let px = |x: f32, y: f32| Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x, y } });
        let vertical_only = d.x == 0.0 && d.y != 0.0;
        let side = vertical_only && tree.state.downcast_ref::<State>().side_until.is_some_and(|t| now < t);
        let mut side_taken = false;
        if side {
            let mut msgs = Vec::new();
            let mut sub = Shell::new(&mut msgs);
            self.content.as_widget_mut().update(&mut tree.children[0], &px(d.y, 0.0), layout, cursor, renderer, clipboard, &mut sub, viewport);
            side_taken = sub.is_event_captured();
            shell.merge(sub, |m| m);
            // Nada horizontal ali (ex.: voltou a rolar uma lista da Dev): sai do modo e rola na vertical.
            tree.state.downcast_mut::<State>().side_until = side_taken.then_some(now + SIDE_HOLD);
        }
        if !side_taken {
            let mut msgs = Vec::new();
            let mut sub = Shell::new(&mut msgs);
            self.content.as_widget_mut().update(&mut tree.children[0], &px(d.x, d.y), layout, cursor, renderer, clipboard, &mut sub, viewport);
            let taken = sub.is_event_captured();
            shell.merge(sub, |m| m);
            if !taken && vertical_only {
                let mut msgs = Vec::new();
                let mut sub = Shell::new(&mut msgs);
                self.content.as_widget_mut().update(&mut tree.children[0], &px(d.y, 0.0), layout, cursor, renderer, clipboard, &mut sub, viewport);
                // Só entra no modo lateral se algo rolou de lado (senão cada quadro varreria a árvore 3 vezes).
                if sub.is_event_captured() {
                    tree.state.downcast_mut::<State>().side_until = Some(now + SIDE_HOLD);
                }
                shell.merge(sub, |m| m);
            }
        }
        shell.capture_event();
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Smooth<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &iced::Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        match event {
            // Dente da roda: acumula e anima nos próximos quadros.
            Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x, y } }) => {
                if !x.is_finite() || !y.is_finite() {
                    return;
                }
                // Teto: girar a roda muito rápido não acumula uma rolagem sem fim (nem NaN em loop de redesenho).
                let st = tree.state.downcast_mut::<State>();
                let cap = 20.0 * LINE;
                st.pending = Vector::new((st.pending.x + x * LINE).clamp(-cap, cap), (st.pending.y + y * LINE).clamp(-cap, cap));
                shell.capture_event();
                shell.request_redraw();
            }
            // Touchpad (já vem em pixels e suave): entrega direto, com o mesmo recurso horizontal.
            Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x, y } }) if x.is_finite() && y.is_finite() => {
                self.wheel(tree, Vector::new(*x, *y), Instant::now(), layout, cursor, renderer, clipboard, shell, viewport);
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
                let st = tree.state.downcast_mut::<State>();
                if st.pending == Vector::ZERO {
                    st.last = None;
                    return;
                }
                let dt = st.last.map_or(1.0 / 60.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(0.1);
                st.last = Some(*now);
                let k = 1.0 - (-dt / TAU).exp();
                let p = st.pending;
                let step = if p.x.abs() < 1.0 && p.y.abs() < 1.0 { p } else { Vector::new(p.x * k, p.y * k) };
                st.pending = p - step;
                if st.pending != Vector::ZERO {
                    shell.request_redraw();
                }
                self.wheel(tree, step, *now, layout, cursor, renderer, clipboard, shell, viewport);
            }
            _ => self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport),
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &iced::Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut iced::Renderer, theme: &iced::Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &iced::Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Smooth<'a, M>> for Element<'a, M> {
    fn from(s: Smooth<'a, M>) -> Self {
        Element::new(s)
    }
}

