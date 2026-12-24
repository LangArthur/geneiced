//! Text that can be selected with the pointer and copied.
//!
//! iced's text cannot be selected. [`Selectable`] wraps it: pressing and
//! dragging selects a part of it, a double click selects a word and a triple
//! click the whole text; Ctrl+C (Cmd+C on macOS) copies the selection.
//! Pressing anywhere else clears it, so that one text at most is selected.
//!
//! It is meant for data shown as text (names, dates, places...) aligned to
//! the top, on the left or centred, on one line or wrapped. Texts with line breaks are shown
//! whole, but only their first line selects precisely.

use std::ops::Range;

use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::Click;
use iced::advanced::mouse::click::Kind;
use iced::advanced::text::{self as core_text, Paragraph, Span, paragraph};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, clipboard, mouse, renderer};
use iced::keyboard::{self, Key};
use iced::widget::{Text, text};
use iced::{Element, Event, Font, Length, Pixels, Point, Rectangle, Size, Vector};

type Renderer = iced::Renderer;
type Theme = iced::Theme;
type Raw = <Renderer as core_text::Renderer>::Paragraph;

/// Selectable text on one line, wrapped or not.
pub fn selectable<'a>(content: impl Into<String>) -> Selectable<'a> {
    Selectable::new(content.into())
}

/// A text that can be selected and copied.
pub struct Selectable<'a> {
    text: Text<'a, Theme, Renderer>,
    content: String,
}

impl std::fmt::Debug for Selectable<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Selectable")
            .field("content", &self.content)
            .finish_non_exhaustive()
    }
}

impl<'a> Selectable<'a> {
    fn new(content: String) -> Self {
        Self {
            text: text(content.clone()),
            content,
        }
    }

    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.text = self.text.size(size);
        self
    }

    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.text = self.text.font(font);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.text = self.text.width(width);
        self
    }

    /// Aligns the lines of the text in its width; the selection follows.
    pub fn align_x(mut self, alignment: impl Into<core_text::Alignment>) -> Self {
        self.text = self.text.align_x(alignment);
        self
    }

    pub fn style(mut self, style: impl Fn(&Theme) -> text::Style + 'a) -> Self {
        self.text = self.text.style(style);
        self
    }

    fn inner<Message>(&self) -> &dyn Widget<Message, Theme, Renderer> {
        &self.text
    }
}

/// The selection of a text, as byte offsets in its content.
#[derive(Debug, Default)]
struct State {
    /// Where the selection started.
    anchor: usize,
    /// Where it ends, following the pointer while it is dragged.
    focus: usize,
    dragging: bool,
    last_click: Option<Click>,
    /// Rectangles behind the selected text, relative to the text's origin.
    highlight: Vec<Rectangle>,
}

/// Whether `tree` is the state of a selectable text with a selection.
pub fn has_selection(tree: &Tree) -> bool {
    tree.tag == tree::Tag::of::<State>() && !tree.state.downcast_ref::<State>().range().is_empty()
}

impl State {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    fn select(&mut self, range: Range<usize>) {
        self.anchor = range.start;
        self.focus = range.end;
    }

    fn clear(&mut self) {
        *self = State {
            last_click: self.last_click,
            ..State::default()
        };
    }
}

/// The largest character boundary of `content` at or before `index`.
fn floor_boundary(content: &str, index: usize) -> usize {
    let mut index = index.min(content.len());
    while !content.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// The word around `index`, or the character there when it is not part of
/// a word.
fn word_at(content: &str, index: usize) -> Range<usize> {
    let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    let start = content[..index]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(index, |(position, _)| position);
    let end = content[index..]
        .char_indices()
        .find(|(_, c)| !is_word(*c))
        .map_or(content.len(), |(position, _)| index + position);
    if start < end {
        return start..end;
    }
    let next = content[index..]
        .chars()
        .next()
        .map_or(index, |c| index + c.len_utf8());
    index..next
}

/// Where the text of `paragraph` starts in its `bounds`, the origin of the
/// paragraph's own coordinates: iced lays a text out as wide as its longest
/// line, then draws it there, as its alignment says.
fn origin(paragraph: &Raw, bounds: Rectangle) -> Point {
    bounds.anchor(
        paragraph.min_bounds(),
        paragraph.align_x(),
        paragraph.align_y(),
    )
}

/// The offset in `content` under `point`, relative to the text's origin.
/// Points above or below the text go to its start or end.
fn offset_at(paragraph: &Raw, content: &str, point: Point) -> usize {
    if point.y < 0.0 {
        return 0;
    }
    if point.y >= paragraph.min_bounds().height {
        return content.len();
    }
    paragraph
        .hit_test(point)
        .map_or(content.len(), |hit| floor_boundary(content, hit.cursor()))
}

/// The rectangles behind `range` of `content`, laid out as `paragraph`.
fn highlight(paragraph: &Raw, content: &str, range: Range<usize>) -> Vec<Rectangle> {
    if range.is_empty() || range.end > content.len() {
        return Vec::new();
    }
    let mut spans: Vec<Span<'_, (), Font>> = Vec::with_capacity(3);
    if range.start > 0 {
        spans.push(Span::new(&content[..range.start]));
    }
    let selected = spans.len();
    spans.push(Span::new(&content[range.clone()]));
    if range.end < content.len() {
        spans.push(Span::new(&content[range.end..]));
    }
    let spanned = Raw::with_spans(core_text::Text {
        content: spans.as_slice(),
        bounds: paragraph.bounds(),
        size: paragraph.size(),
        line_height: paragraph.line_height(),
        font: paragraph.font(),
        align_x: paragraph.align_x(),
        align_y: paragraph.align_y(),
        shaping: paragraph.shaping(),
        wrapping: paragraph.wrapping(),
    });
    spanned.span_bounds(selected)
}

fn raw(tree: &Tree) -> &Raw {
    tree.children[0]
        .state
        .downcast_ref::<paragraph::Plain<Raw>>()
        .raw()
}

impl<Message> Widget<Message, Theme, Renderer> for Selectable<'_> {
    fn size(&self) -> Size<Length> {
        Widget::<Message, Theme, Renderer>::size(&self.text)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(self.inner::<Message>())]
    }

    fn diff(&self, tree: &mut Tree) {
        // Another text in the same place: its selection is gone.
        let previous = tree.children[0]
            .state
            .downcast_ref::<paragraph::Plain<Raw>>()
            .content();
        if previous != self.content {
            tree.state.downcast_mut::<State>().clear();
        }
        tree.diff_children(&[self.inner::<Message>()]);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = Widget::<Message, Theme, Renderer>::layout(
            &mut self.text,
            &mut tree.children[0],
            renderer,
            limits,
        );
        // The text may have wrapped differently.
        let range = tree.state.downcast_ref::<State>().range();
        let rectangles = highlight(raw(tree), &self.content, range);
        tree.state.downcast_mut::<State>().highlight = rectangles;
        node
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
        let state = tree.state.downcast_ref::<State>();
        if !state.highlight.is_empty() {
            let origin = origin(raw(tree), layout.bounds());
            let color = theme.extended_palette().primary.weak.color;
            for rectangle in &state.highlight {
                renderer::Renderer::fill_quad(
                    renderer,
                    renderer::Quad {
                        bounds: *rectangle + Vector::new(origin.x, origin.y),
                        ..renderer::Quad::default()
                    },
                    color,
                );
            }
        }
        self.inner::<Message>().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        // The text, for text lookups.
        Widget::<Message, Theme, Renderer>::operate(
            &mut self.text,
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let origin = origin(raw(tree), bounds);
        let selection = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let state = tree.state.downcast_mut::<State>();
                let Some(position) = cursor.position_over(bounds) else {
                    if state.dragging || !state.range().is_empty() {
                        state.clear();
                        shell.request_redraw();
                    }
                    return;
                };
                let offset = offset_at(
                    raw(tree),
                    &self.content,
                    position - Vector::new(origin.x, origin.y),
                );
                let state = tree.state.downcast_mut::<State>();
                let click = Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                match click.kind() {
                    Kind::Single => {
                        state.select(offset..offset);
                        state.dragging = true;
                    }
                    Kind::Double => {
                        state.select(word_at(&self.content, offset));
                        state.dragging = false;
                    }
                    Kind::Triple => {
                        state.select(0..self.content.len());
                        state.dragging = false;
                    }
                }
                true
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
                if tree.state.downcast_ref::<State>().dragging =>
            {
                // The cursor, unlike the event, follows the scrollables
                // around the text.
                let Some(position) = cursor.position() else {
                    return;
                };
                let offset = offset_at(
                    raw(tree),
                    &self.content,
                    position - Vector::new(origin.x, origin.y),
                );
                let state = tree.state.downcast_mut::<State>();
                if state.focus == offset {
                    return;
                }
                state.focus = offset;
                true
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                tree.state.downcast_mut::<State>().dragging = false;
                false
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if modifiers.command() && !shell.is_event_captured() =>
            {
                let range = tree.state.downcast_ref::<State>().range();
                let copy = matches!(key.as_ref(), Key::Character(c) if c.eq_ignore_ascii_case("c"));
                if copy && !range.is_empty() {
                    clipboard.write(clipboard::Kind::Standard, self.content[range].to_owned());
                    shell.capture_event();
                }
                false
            }
            _ => false,
        };
        if selection {
            let range = tree.state.downcast_ref::<State>().range();
            let rectangles = highlight(raw(tree), &self.content, range);
            tree.state.downcast_mut::<State>().highlight = rectangles;
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a, Message: 'a> From<Selectable<'a>> for Element<'a, Message> {
    fn from(selectable: Selectable<'a>) -> Self {
        Element::new(selectable)
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::text::{Alignment, LineHeight, Shaping, Wrapping};
    use iced::alignment::Vertical;
    use iced::event;
    use iced::keyboard::{Location, Modifiers, key};
    use iced::widget::column;
    use iced_test::simulator;

    use super::*;

    #[test]
    fn words_are_found_around_an_offset() {
        let content = "Jeanne d’Arc, 1412";
        assert_eq!(&content[word_at(content, 2)], "Jeanne");
        assert_eq!(&content[word_at(content, 0)], "Jeanne");
        assert_eq!(&content[word_at(content, 8)], "d’Arc");
        // At the end of a word, that word.
        let comma = content.find(',').unwrap();
        assert_eq!(&content[word_at(content, comma)], "d’Arc");
        // Punctuation and spaces are selected alone.
        assert_eq!(&content[word_at(content, comma + 1)], " ");
        assert_eq!(&content[word_at(content, content.len())], "1412");
        assert_eq!(word_at("", 0), 0..0);
    }

    #[test]
    fn offsets_stay_on_character_boundaries() {
        let content = "Zéphyrine";
        assert_eq!(floor_boundary(content, 2), 1);
        assert_eq!(floor_boundary(content, 3), 3);
        assert_eq!(floor_boundary(content, 99), content.len());
    }

    #[test]
    fn the_selection_runs_from_the_anchor_to_the_focus() {
        // Dragged leftwards.
        let mut state = State {
            anchor: 5,
            focus: 2,
            ..State::default()
        };
        assert_eq!(state.range(), 2..5);
        state.select(1..4);
        assert_eq!(state.range(), 1..4);
        state.clear();
        assert!(state.range().is_empty());
    }

    fn paragraph(content: &str, width: f32) -> Raw {
        aligned(content, width, Alignment::Default)
    }

    fn aligned(content: &str, width: f32, align_x: Alignment) -> Raw {
        Raw::with_text(core_text::Text {
            content,
            bounds: Size::new(width, f32::INFINITY),
            size: Pixels(16.0),
            line_height: LineHeight::default(),
            font: Font::DEFAULT,
            align_x,
            align_y: Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::Word,
        })
    }

    #[test]
    fn the_pointer_gives_byte_offsets_in_the_text() {
        let content = "Zéphyrine Valbrume";
        let raw = paragraph(content, f32::INFINITY);
        let height = raw.min_bounds().height;
        assert_eq!(offset_at(&raw, content, Point::new(0.5, height / 2.0)), 0);
        assert_eq!(
            offset_at(&raw, content, Point::new(5000.0, height / 2.0)),
            content.len()
        );
        assert_eq!(offset_at(&raw, content, Point::new(10.0, -4.0)), 0);
        assert_eq!(
            offset_at(&raw, content, Point::new(10.0, height + 4.0)),
            content.len()
        );
        // Past the "é", the offset counts its two bytes.
        let second_word = content.find('V').unwrap();
        let rectangles = highlight(&raw, content, second_word..content.len());
        assert_eq!(rectangles.len(), 1);
        let start = rectangles[0].position();
        assert_eq!(
            offset_at(&raw, content, Point::new(start.x + 1.0, height / 2.0)),
            second_word
        );
    }

    #[test]
    fn a_centred_text_is_selected_where_it_is_drawn() {
        let content = "Zéphyrine Valbrume";
        let centred = aligned(content, 600.0, Alignment::Center);
        let size = centred.min_bounds();
        let bounds = Rectangle::new(Point::new(20.0, 10.0), Size::new(600.0, size.height));
        // In the middle of its bounds, where iced draws it.
        let start = origin(&centred, bounds);
        assert!((start.x - (20.0 + (600.0 - size.width) / 2.0)).abs() < 0.01);
        assert_eq!(start.y, 10.0);
        // Laid out as wide as its line: the same coordinates as on the left.
        let word = content.find('V').unwrap();
        let left = paragraph(content, 600.0);
        assert_eq!(
            highlight(&centred, content, word..content.len()),
            highlight(&left, content, word..content.len())
        );
        assert_eq!(origin(&left, bounds), bounds.position());
    }

    #[test]
    fn a_wrapped_selection_is_highlighted_on_each_line() {
        let content = "Saint-Genis-les-Ollières près de Lyon";
        let narrow = paragraph(content, 120.0);
        assert!(narrow.min_bounds().height > paragraph(content, f32::INFINITY).min_bounds().height);
        let rectangles = highlight(&narrow, content, 0..content.len());
        assert!(rectangles.len() > 1, "{rectangles:?}");
        assert!(highlight(&narrow, content, 3..3).is_empty());
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Message {}

    fn view() -> Element<'static, Message> {
        column![
            selectable("Aube Valbrume").size(16),
            selectable("Ilda Corbel").size(16),
        ]
        .into()
    }

    fn copy() -> Event {
        let key = Key::Character("c".into());
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::COMMAND,
            repeat: false,
            text: None,
        })
    }

    #[test]
    fn a_selection_is_copied_with_ctrl_c() {
        let mut ui = simulator(view());
        // Found by its text, like any other text.
        let name = ui.find("Aube Valbrume").unwrap();
        let center = name.visible_bounds().unwrap().center();
        // Nothing selected: Ctrl+C is left to other widgets.
        assert_eq!(ui.simulate([copy()]), [event::Status::Ignored]);

        ui.point_at(center);
        ui.simulate(simulator::click());
        ui.simulate(simulator::click());
        assert_eq!(ui.simulate([copy()]), [event::Status::Captured]);

        // Pressing elsewhere clears the selection.
        ui.point_at(Point::new(center.x, 500.0));
        ui.simulate(simulator::click());
        assert_eq!(ui.simulate([copy()]), [event::Status::Ignored]);
    }
}
