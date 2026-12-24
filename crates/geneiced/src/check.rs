//! A checkbox that the keyboard can reach.
//!
//! iced's checkbox is not focusable: Tab skips it. [`Check`] wraps one, like
//! [`crate::select`] wraps the pick list: it takes part in focus moves (Tab,
//! Shift+Tab), shows a focus ring and is toggled with Space. Clicks still go
//! to the checkbox.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{Checkbox, checkbox};
use iced::{Border, Color, Element, Event, Length, Pixels, Rectangle, Size};

type Renderer = iced::Renderer;
type Theme = iced::Theme;

/// Space between the checkbox and its focus ring.
const RING_GAP: f32 = 2.0;
const RING_WIDTH: f32 = 2.0;
/// How far the focus ring goes past the checkbox and its label: an area that
/// clips its contents needs this much room around them.
pub const RING_OUTSET: f32 = RING_GAP + RING_WIDTH;

/// Creates a [`Check`] with a label.
pub fn check<'a, Message>(
    label: impl Into<String>,
    is_checked: bool,
    on_toggle: impl Fn(bool) -> Message + Clone + 'a,
) -> Check<'a, Message>
where
    Message: Clone + 'a,
{
    Check {
        checkbox: checkbox(is_checked)
            .label(label.into())
            .on_toggle(on_toggle.clone()),
        is_checked,
        on_toggle: Box::new(on_toggle),
        id: None,
    }
}

/// A checkbox that can be focused and toggled with the keyboard.
pub struct Check<'a, Message> {
    checkbox: Checkbox<'a, Message, Theme, Renderer>,
    is_checked: bool,
    on_toggle: Box<dyn Fn(bool) -> Message + 'a>,
    id: Option<Id>,
}

impl<Message> std::fmt::Debug for Check<'_, Message> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Check")
            .field("is_checked", &self.is_checked)
            .finish_non_exhaustive()
    }
}

impl<'a, Message> Check<'a, Message>
where
    Message: Clone + 'a,
{
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.checkbox = self.checkbox.size(size);
        self
    }

    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.checkbox = self.checkbox.text_size(size);
        self
    }

    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.checkbox = self.checkbox.spacing(spacing);
        self
    }

    fn inner(&self) -> &dyn Widget<Message, Theme, Renderer> {
        &self.checkbox
    }
}

#[derive(Debug, Default)]
struct State {
    focused: bool,
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<'a, Message> Widget<Message, Theme, Renderer> for Check<'a, Message>
where
    Message: Clone + 'a,
{
    fn size(&self) -> Size<Length> {
        self.inner().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.checkbox
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.inner().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        if tree.state.downcast_ref::<State>().focused {
            let bounds = layout.bounds();
            let ring = Rectangle {
                x: bounds.x - RING_OUTSET,
                y: bounds.y - RING_OUTSET,
                width: bounds.width + 2.0 * RING_OUTSET,
                height: bounds.height + 2.0 * RING_OUTSET,
            };
            renderer::Renderer::fill_quad(
                renderer,
                renderer::Quad {
                    bounds: ring,
                    border: Border {
                        color: theme.extended_palette().primary.base.color,
                        width: RING_WIDTH,
                        radius: 4.0.into(),
                    },
                    ..renderer::Quad::default()
                },
                Color::TRANSPARENT,
            );
        }
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(self.inner())]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[self.inner()]);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(self.id.as_ref(), layout.bounds(), state);
        // The label, for text lookups.
        self.checkbox
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                let focused = cursor.is_over(layout.bounds());
                if focused != state.focused {
                    state.focused = focused;
                    shell.request_redraw();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if state.focused
                    && modifiers.is_empty()
                    && !shell.is_event_captured()
                    && key.as_ref() == Key::Named(Named::Space) =>
            {
                shell.publish((self.on_toggle)(!self.is_checked));
                shell.capture_event();
                return;
            }
            _ => {}
        }
        self.checkbox.update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.inner()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
}

impl<'a, Message> From<Check<'a, Message>> for Element<'a, Message>
where
    Message: Clone + 'a,
{
    fn from(check: Check<'a, Message>) -> Self {
        Element::new(check)
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced::widget::{column, text_input};
    use iced_test::simulator;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Toggled(bool),
        Typed(String),
    }

    fn view(is_checked: bool) -> Element<'static, Message> {
        column![
            check("Noble", is_checked, Message::Toggled),
            text_input("", "").on_input(Message::Typed),
        ]
        .into()
    }

    #[test]
    fn space_toggles_a_focused_check() {
        let mut ui = simulator(view(false));
        // Not focused yet: Space does nothing.
        ui.tap_key(Named::Space);
        ui.point_at(Point::new(6.0, 6.0));
        ui.simulate(simulator::click());
        ui.tap_key(Named::Space);
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, [Message::Toggled(true), Message::Toggled(true)]);

        let mut ui = simulator(view(true));
        ui.point_at(Point::new(6.0, 6.0));
        ui.simulate(simulator::click());
        // Clicking elsewhere takes the focus away.
        ui.point_at(Point::new(6.0, 300.0));
        ui.simulate(simulator::click());
        ui.tap_key(Named::Space);
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, [Message::Toggled(false)]);
    }

    #[test]
    fn the_check_takes_part_in_focus_moves() {
        use iced::advanced::widget::operation::{Outcome, focusable};
        let mut state = State::default();
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(100.0, 20.0));
        let mut count = focusable::count();
        count.focusable(None, bounds, &mut state);
        assert!(matches!(count.finish(), Outcome::Some(found) if found.total == 1));
    }
}
