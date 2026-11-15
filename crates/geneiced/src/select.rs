//! A drop-down list that the keyboard can reach.
//!
//! iced's pick list is not focusable: Tab skips it. [`Select`] wraps one and
//! adds what forms need: it takes part in focus moves (Tab, Shift+Tab), shows
//! a focus ring, changes its value with the arrow keys and opens its list
//! with Space or Enter. Clicks still go to the pick list.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{PickList, pick_list};
use iced::{Border, Color, Element, Event, Length, Padding, Pixels, Rectangle, Size, Vector};

type Renderer = iced::Renderer;
type Theme = iced::Theme;

/// Space between the list and its focus ring.
const RING_GAP: f32 = 2.0;
const RING_WIDTH: f32 = 2.0;

/// Creates a [`Select`] showing `selected` among `options`.
pub fn select<'a, T, Message>(
    options: Vec<T>,
    selected: Option<T>,
    on_select: impl Fn(T) -> Message + Clone + 'a,
) -> Select<'a, T, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    Select::new(options, selected, on_select)
}

/// A pick list that can be focused and used with the keyboard.
pub struct Select<'a, T, Message>
where
    T: ToString + PartialEq + Clone,
{
    pick_list: PickList<'a, T, Vec<T>, T, Message, Theme, Renderer>,
    options: Vec<T>,
    selected: Option<usize>,
    on_select: Box<dyn Fn(T) -> Message + 'a>,
    id: Option<Id>,
    /// Whether the arrow keys change the value. Lists whose entries are
    /// actions (such as "Add an event…") only open with Space or Enter.
    arrows: bool,
}

impl<T, Message> std::fmt::Debug for Select<'_, T, Message>
where
    T: ToString + PartialEq + Clone,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Select")
            .field("options", &self.options.len())
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl<'a, T, Message> Select<'a, T, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    pub fn new(
        options: Vec<T>,
        selected: Option<T>,
        on_select: impl Fn(T) -> Message + Clone + 'a,
    ) -> Self {
        let index = selected
            .as_ref()
            .and_then(|value| options.iter().position(|option| option == value));
        Self {
            pick_list: pick_list(options.clone(), selected, on_select.clone()),
            options,
            selected: index,
            on_select: Box::new(on_select),
            id: None,
            arrows: true,
        }
    }

    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.pick_list = self.pick_list.placeholder(placeholder);
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.pick_list = self.pick_list.padding(padding);
        self
    }

    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.pick_list = self.pick_list.text_size(size);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.pick_list = self.pick_list.width(width);
        self
    }

    /// Whether the arrow keys change the value (the default).
    pub fn arrows(mut self, arrows: bool) -> Self {
        self.arrows = arrows;
        self
    }

    fn inner(&self) -> &dyn Widget<Message, Theme, Renderer> {
        &self.pick_list
    }
}

/// The entry an arrow key moves to: the next or previous one, without
/// wrapping around. `None` when there is nowhere to go.
fn step(selected: Option<usize>, len: usize, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match (selected, forward) {
        (None, true) => Some(0),
        (None, false) => Some(len - 1),
        (Some(index), true) => (index + 1 < len).then_some(index + 1),
        (Some(index), false) => index.checked_sub(1),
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

/// Reports the select to a widget operation, as a focusable widget.
fn report<T>(
    state: &mut State,
    id: Option<&Id>,
    bounds: Rectangle,
    operation: &mut dyn Operation<T>,
) {
    operation.focusable(id, bounds, state);
}

impl<'a, T, Message> Widget<Message, Theme, Renderer> for Select<'a, T, Message>
where
    T: ToString + PartialEq + Clone + 'a,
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
        self.pick_list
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
                x: bounds.x - RING_GAP,
                y: bounds.y - RING_GAP,
                width: bounds.width + 2.0 * RING_GAP,
                height: bounds.height + 2.0 * RING_GAP,
            };
            renderer::Renderer::fill_quad(
                renderer,
                renderer::Quad {
                    bounds: ring,
                    border: Border {
                        color: theme.extended_palette().primary.base.color,
                        width: RING_WIDTH,
                        radius: 6.0.into(),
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
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        report(state, self.id.as_ref(), layout.bounds(), operation);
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
                if state.focused && modifiers.is_empty() && !shell.is_event_captured() =>
            {
                match key.as_ref() {
                    Key::Named(named @ (Named::ArrowDown | Named::ArrowUp))
                    | Key::Named(named @ (Named::ArrowRight | Named::ArrowLeft))
                        if self.arrows =>
                    {
                        let forward = matches!(named, Named::ArrowDown | Named::ArrowRight);
                        if let Some(index) = step(self.selected, self.options.len(), forward)
                            && let Some(option) = self.options.get(index)
                        {
                            shell.publish((self.on_select)(option.clone()));
                        }
                        shell.capture_event();
                        return;
                    }
                    Key::Named(Named::Space | Named::Enter) => {
                        // Opens the list as a click in its middle would.
                        let center = layout.bounds().center();
                        self.pick_list.update(
                            &mut tree.children[0],
                            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                            layout,
                            mouse::Cursor::Available(center),
                            renderer,
                            clipboard,
                            shell,
                            viewport,
                        );
                        shell.capture_event();
                        return;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.pick_list.update(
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

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.pick_list.overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, T, Message> From<Select<'a, T, Message>> for Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    fn from(select: Select<'a, T, Message>) -> Self {
        Element::new(select)
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced::advanced::widget::operation::{Outcome, focusable};
    use iced::widget::{column, text_input};
    use iced_test::simulator;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Chosen(&'static str),
        Typed(String),
    }

    const OPTIONS: [&str; 3] = ["Exact", "About", "Before"];

    fn view(selected: &'static str) -> Element<'static, Message> {
        column![
            select(OPTIONS.to_vec(), Some(selected), Message::Chosen).width(Length::Fill),
            text_input("", "").on_input(Message::Typed),
        ]
        .into()
    }

    #[test]
    fn arrows_move_without_wrapping_around() {
        assert_eq!(step(None, 3, true), Some(0));
        assert_eq!(step(None, 3, false), Some(2));
        assert_eq!(step(Some(0), 3, true), Some(1));
        assert_eq!(step(Some(2), 3, true), None);
        assert_eq!(step(Some(0), 3, false), None);
        assert_eq!(step(None, 0, true), None);
    }

    #[test]
    fn the_select_takes_part_in_focus_moves() {
        let mut state = State::default();
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(100.0, 30.0));
        let mut count = focusable::count();
        report(&mut state, None, bounds, &mut count);
        assert!(matches!(count.finish(), Outcome::Some(found) if found.total == 1));

        let id = Id::new("sex");
        let mut focus = focusable::focus::<()>(id.clone());
        report(&mut state, Some(&id), bounds, &mut focus);
        assert!(state.is_focused());
        // Focusing another widget takes the focus away.
        let mut focus = focusable::focus::<()>(Id::new("last-name"));
        report(&mut state, Some(&id), bounds, &mut focus);
        assert!(!state.is_focused());
    }

    #[test]
    fn a_clicked_select_changes_with_the_arrow_keys() {
        let mut ui = simulator(view("About"));
        // Not focused yet: the arrows do nothing.
        ui.tap_key(Named::ArrowDown);
        ui.point_at(Point::new(20.0, 10.0));
        ui.simulate(simulator::click());
        ui.tap_key(Named::ArrowDown);
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, [Message::Chosen("Before")]);

        let mut ui = simulator(view("Exact"));
        ui.point_at(Point::new(20.0, 10.0));
        ui.simulate(simulator::click());
        // Clicking elsewhere takes the focus away.
        ui.point_at(Point::new(20.0, 300.0));
        ui.simulate(simulator::click());
        ui.tap_key(Named::ArrowUp);
        assert!(ui.into_messages().next().is_none());
    }
}
