//! A list dropping down under a field, over what follows it.
//!
//! A column lays its children one under the other, so a list shown under a
//! field there pushes down everything after it. [`DropDown`] shows the list
//! in an overlay instead: under the field, over the rest of the page, and
//! following the field when the page scrolls. The field keeps its place and
//! size whether the list is shown or not.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

type Renderer = iced::Renderer;
type Theme = iced::Theme;

/// Space between the field and the list under it.
const GAP: f32 = 4.0;

/// `field`, with `list`, when there is one, dropping down under it.
pub fn drop_down<'a, Message: 'a>(
    field: impl Into<Element<'a, Message>>,
    list: Option<Element<'a, Message>>,
) -> DropDown<'a, Message> {
    DropDown {
        field: field.into(),
        list,
    }
}

/// A field and the list dropping down under it.
pub struct DropDown<'a, Message> {
    field: Element<'a, Message>,
    list: Option<Element<'a, Message>>,
}

impl<Message> std::fmt::Debug for DropDown<'_, Message> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DropDown")
            .field("open", &self.list.is_some())
            .finish_non_exhaustive()
    }
}

impl<Message> DropDown<'_, Message> {
    fn widgets(&self) -> Vec<&dyn Widget<Message, Theme, Renderer>> {
        std::iter::once(self.field.as_widget())
            .chain(self.list.as_ref().map(Element::as_widget))
            .collect()
    }
}

impl<Message> Widget<Message, Theme, Renderer> for DropDown<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.field.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.field
            .as_widget_mut()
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
        self.field.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn children(&self) -> Vec<Tree> {
        self.widgets().into_iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.widgets());
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.field
            .as_widget_mut()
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
        self.field.as_widget_mut().update(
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
        self.field.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let (field_tree, list_tree) = tree.children.split_at_mut(1);
        let field = self.field.as_widget_mut().overlay(
            &mut field_tree[0],
            layout,
            renderer,
            viewport,
            translation,
        );
        let bounds = layout.bounds();
        let list = self
            .list
            .as_mut()
            .zip(list_tree.first_mut())
            .map(|(content, tree)| {
                overlay::Element::new(Box::new(List {
                    content,
                    tree,
                    position: Point::new(bounds.x, bounds.y + bounds.height + GAP) + translation,
                }))
            });
        match (field, list) {
            (Some(field), Some(list)) => {
                Some(overlay::Group::with_children(vec![field, list]).overlay())
            }
            (field, list) => field.or(list),
        }
    }
}

impl<'a, Message: 'a> From<DropDown<'a, Message>> for Element<'a, Message> {
    fn from(drop_down: DropDown<'a, Message>) -> Self {
        Element::new(drop_down)
    }
}

/// The list, at `position` in the window.
struct List<'a, 'b, Message> {
    content: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    position: Point,
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for List<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        // What is left of the window under the field and on its right.
        let room = Size::new(
            (bounds.width - self.position.x).max(0.0),
            (bounds.height - self.position.y).max(0.0),
        );
        self.content
            .as_widget_mut()
            .layout(self.tree, renderer, &layout::Limits::new(Size::ZERO, room))
            .move_to(self.position)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.content.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        self.content.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let interaction = self.content.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        );
        // iced gives the pointer to the page under an overlay reporting no
        // interaction: between its entries, the list would let presses
        // through to what it covers.
        if interaction == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Idle
        } else {
            interaction
        }
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            self.tree,
            layout,
            renderer,
            &layout.bounds(),
            Vector::ZERO,
        )
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::{button, column, text, text_input};
    use iced_test::{selector, simulator};

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Chosen,
        Under,
    }

    fn view(open: bool) -> Element<'static, Message> {
        let list = open.then(|| button(text("Ilda Corbel")).on_press(Message::Chosen).into());
        column![
            drop_down(text_input("Search", "ilda").id("field"), list),
            text("Below"),
        ]
        .spacing(8)
        .into()
    }

    #[test]
    fn the_list_drops_over_what_follows_the_field() {
        let mut closed = simulator(view(false));
        let below = closed.find("Below").unwrap().bounds();
        assert!(closed.find("Ilda Corbel").is_err());

        let mut open = simulator(view(true));
        // What follows the field stays where it was.
        assert_eq!(open.find("Below").unwrap().bounds(), below);
        let field = open.find(selector::id("field")).unwrap().bounds();
        let entry = open.find("Ilda Corbel").unwrap().bounds();
        assert!(entry.y >= field.y + field.height + GAP);
        assert!(entry.y < below.y + below.height);
        // Its entries are used as usual.
        open.click("Ilda Corbel").unwrap();
        assert_eq!(open.into_messages().collect::<Vec<_>>(), [Message::Chosen]);
    }

    #[test]
    fn presses_between_entries_do_not_reach_what_the_list_covers() {
        let list = column![
            button(text("First")).on_press(Message::Chosen),
            button(text("Second")).on_press(Message::Chosen),
        ]
        .spacing(20)
        .into();
        let view: Element<'_, Message> = column![
            drop_down(text_input("Search", "").id("field"), Some(list)),
            button(text("Under"))
                .width(Length::Fill)
                .height(Length::Fixed(200.0))
                .on_press(Message::Under),
        ]
        .into();
        let mut ui = simulator(view);
        let first = ui.find("First").unwrap().bounds();
        let gap = Point::new(first.x + 2.0, first.y + first.height + 10.0);
        let under = ui.find("Under").unwrap().bounds();
        let covered = ui.find(selector::id("field")).unwrap().bounds();
        assert!(gap.y > covered.y + covered.height && gap.y < under.y + under.height);

        ui.point_at(gap);
        let _ = ui.simulate(simulator::click());
        assert_eq!(ui.into_messages().count(), 0);
    }
}
