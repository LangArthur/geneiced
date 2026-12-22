//! Cut, copy and paste from the Edit menu.
//!
//! iced's text fields cut, copy and paste on Ctrl+X, Ctrl+C and Ctrl+V,
//! and leave their focus on any press outside them, such as a press on the
//! menu bar. [`Scope`] wraps the window under the menu bar so that the Edit
//! menu can work like these keys:
//!
//! - a press outside the scope (on the menu bar) does not reach its
//!   content, so a field keeps its focus and its selection while a menu is
//!   used, and the [selectable texts](crate::selectable) keep theirs;
//! - it answers a [`Request`]: it says what the Edit menu can act on now
//!   ([`Targets`]), and for a menu action it first hands its content the
//!   key presses of the matching shortcut, which the focused field (or a
//!   selected text, for a copy) handles as if they were typed.

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::highlighter::PlainText;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::keyboard::{self, Key, Location, Modifiers, key};
use iced::widget::{text_editor, text_input};
use iced::{Element, Event, Length, Rectangle, Size, Vector, touch};

use crate::notes_page::MarkdownHighlighter;
use crate::selectable;

type Renderer = iced::Renderer;
type Theme = iced::Theme;
type Paragraph = <Renderer as iced::advanced::text::Renderer>::Paragraph;

/// An action of the Edit menu on text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Cut,
    Copy,
    Paste,
}

impl Action {
    /// The letter of its shortcut, with Ctrl.
    fn letter(self) -> &'static str {
        match self {
            Action::Cut => "x",
            Action::Copy => "c",
            Action::Paste => "v",
        }
    }

    fn code(self) -> key::Code {
        match self {
            Action::Cut => key::Code::KeyX,
            Action::Copy => key::Code::KeyC,
            Action::Paste => key::Code::KeyV,
        }
    }

    /// The events of its shortcut, the modifiers `held` given back after.
    fn events(self, held: Modifiers) -> [Event; 4] {
        shortcut_events(self.letter(), self.code(), held)
    }
}

/// What the Edit menu can act on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Targets {
    /// A text field has the focus: cutting, copying and pasting act on it.
    pub field: bool,
    /// A text showing data has a selection, which copying takes.
    pub selection: bool,
}

/// What the scope is asked to do, once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// Tell what the Edit menu can act on.
    Targets,
    /// Run an action, then tell what can be acted on.
    Run(Action),
}

/// A task for the scope. Its serial numbers grow, so that the scope does
/// each task once whatever the number of times it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub serial: u64,
    pub task: Task,
}

/// Wraps `content`, answering `request` with `on_answer`.
pub fn scope<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    request: Option<Request>,
    on_answer: fn(u64, Targets) -> Message,
) -> Scope<'a, Message> {
    Scope {
        content: content.into(),
        request,
        on_answer,
    }
}

/// See the [module](self) documentation.
pub struct Scope<'a, Message> {
    content: Element<'a, Message>,
    request: Option<Request>,
    on_answer: fn(u64, Targets) -> Message,
}

impl<Message> std::fmt::Debug for Scope<'_, Message> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scope")
            .field("request", &self.request)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
struct State {
    /// The serial number of the last request done.
    done: u64,
    /// The modifiers held, given back after the key presses of an action.
    modifiers: Modifiers,
}

impl<Message> Widget<Message, Theme, Renderer> for Scope<'_, Message> {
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

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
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
        self.content.as_widget().draw(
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
        self.content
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
        let state = tree.state.downcast_mut::<State>();
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) = event {
            state.modifiers = *modifiers;
        }
        if let Some(request) = self.request.filter(|request| request.serial > state.done) {
            state.done = request.serial;
            let held = state.modifiers;
            if let Task::Run(action) = request.task {
                for key_event in action.events(held) {
                    // Each key event has its own shell: a widget capturing
                    // one must not mark the event being handled as captured.
                    let mut messages = Vec::new();
                    let mut keys = Shell::new(&mut messages);
                    self.content.as_widget_mut().update(
                        &mut tree.children[0],
                        &key_event,
                        layout,
                        cursor,
                        renderer,
                        clipboard,
                        &mut keys,
                        viewport,
                    );
                    let redraw = keys.redraw_request();
                    let layout_invalid = keys.is_layout_invalid();
                    let widgets_invalid = keys.are_widgets_invalid();
                    drop(keys);
                    for message in messages {
                        shell.publish(message);
                    }
                    shell.request_redraw_at(redraw);
                    if layout_invalid {
                        shell.invalidate_layout();
                    }
                    if widgets_invalid {
                        shell.invalidate_widgets();
                    }
                }
            }
            shell.publish((self.on_answer)(request.serial, targets(&tree.children[0])));
        }
        let pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        );
        if pressed
            && cursor
                .position()
                .is_some_and(|position| !layout.bounds().contains(position))
        {
            // On the menu bar: the fields keep their focus and selection.
            return;
        }
        self.content.as_widget_mut().update(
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
        self.content.as_widget().mouse_interaction(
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
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Scope<'a, Message>> for Element<'a, Message> {
    fn from(scope: Scope<'a, Message>) -> Self {
        Element::new(scope)
    }
}

/// The events of a shortcut: Ctrl pressed, the key of `letter` pressed then
/// released, and the modifiers `held` again.
fn shortcut_events(letter: &'static str, code: key::Code, held: Modifiers) -> [Event; 4] {
    let key = Key::Character(letter.into());
    let physical_key = key::Physical::Code(code);
    [
        Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::COMMAND)),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key,
            location: Location::Standard,
            modifiers: Modifiers::COMMAND,
            text: None,
            repeat: false,
        }),
        Event::Keyboard(keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key,
            location: Location::Standard,
            modifiers: Modifiers::COMMAND,
        }),
        Event::Keyboard(keyboard::Event::ModifiersChanged(held)),
    ]
}

/// What the Edit menu can act on in a widget tree.
fn targets(tree: &Tree) -> Targets {
    let mut targets = Targets::default();
    let mut pending = vec![tree];
    while let Some(tree) = pending.pop() {
        if tree.tag == tree::Tag::of::<text_input::State<Paragraph>>() {
            let state = tree.state.downcast_ref::<text_input::State<Paragraph>>();
            targets.field |= state.is_focused();
        } else if tree.tag == tree::Tag::of::<text_editor::State<PlainText>>() {
            let state = tree.state.downcast_ref::<text_editor::State<PlainText>>();
            targets.field |= state.is_focused();
        } else if tree.tag == tree::Tag::of::<text_editor::State<MarkdownHighlighter>>() {
            let state = tree
                .state
                .downcast_ref::<text_editor::State<MarkdownHighlighter>>();
            targets.field |= state.is_focused();
        } else {
            targets.selection |= selectable::has_selection(tree);
        }
        pending.extend(tree.children.iter());
    }
    targets
}

#[cfg(test)]
mod tests {
    use iced::advanced::clipboard::Kind;
    use iced::advanced::renderer::Headless;
    use iced::widget::{column, space, text_input};
    use iced::{Font, Pixels, Point};
    use iced_test::runtime::user_interface::{Cache, UserInterface};

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Input(String),
        Answer(u64, Targets),
    }

    /// Height of the band above the scope, standing for the menu bar.
    const BAR: f32 = 40.0;
    const FIELD: (f32, f32) = (20.0, BAR + 12.0);
    const TEXT: (f32, f32) = (20.0, BAR + 60.0);
    const ELSEWHERE: (f32, f32) = (400.0, 500.0);

    /// A clipboard in memory.
    #[derive(Default)]
    struct Board(Option<String>);

    impl Clipboard for Board {
        fn read(&self, _kind: Kind) -> Option<String> {
            self.0.clone()
        }

        fn write(&mut self, _kind: Kind, contents: String) {
            self.0 = Some(contents);
        }
    }

    /// A window showing a field and a text under a menu bar, rebuilt from
    /// its state after every message like the application.
    struct Window {
        renderer: iced::Renderer,
        cache: Cache,
        cursor: mouse::Cursor,
        clipboard: Board,
        value: String,
        request: Option<Request>,
        answers: Vec<(u64, Targets)>,
    }

    impl Window {
        fn new(value: &str) -> Self {
            let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
                Font::DEFAULT,
                Pixels(16.0),
                None,
            ))
            .expect("a headless renderer");
            Self {
                renderer,
                cache: Cache::default(),
                cursor: mouse::Cursor::Unavailable,
                clipboard: Board::default(),
                value: value.to_owned(),
                request: None,
                answers: Vec::new(),
            }
        }

        fn events(&mut self, events: &[Event]) {
            let view: Element<'_, Message> = column![
                space().height(BAR),
                scope(
                    column![
                        text_input("", &self.value)
                            .on_input(Message::Input)
                            .width(Length::Fixed(300.0)),
                        space().height(20),
                        selectable::selectable("A text showing data"),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill),
                    self.request,
                    Message::Answer,
                ),
            ]
            .into();
            let mut ui = UserInterface::build(
                view,
                Size::new(800.0, 600.0),
                std::mem::take(&mut self.cache),
                &mut self.renderer,
            );
            let mut messages = Vec::new();
            let _ = ui.update(
                events,
                self.cursor,
                &mut self.renderer,
                &mut self.clipboard,
                &mut messages,
            );
            self.cache = ui.into_cache();
            for message in messages {
                match message {
                    Message::Input(value) => self.value = value,
                    Message::Answer(serial, targets) => self.answers.push((serial, targets)),
                }
            }
        }

        fn click(&mut self, (x, y): (f32, f32), times: usize) {
            let position = Point::new(x, y);
            self.cursor = mouse::Cursor::Available(position);
            self.events(&[Event::Mouse(mouse::Event::CursorMoved { position })]);
            for _ in 0..times {
                self.events(&[
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ]);
            }
        }

        /// Asks the scope `task`, and returns what it answered.
        fn ask(&mut self, serial: u64, task: Task) -> Targets {
            self.request = Some(Request { serial, task });
            self.events(&[Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))]);
            let (answered, targets) = self.answers.pop().expect("an answer");
            assert_eq!(answered, serial);
            targets
        }

        fn select_all(&mut self) {
            self.events(&shortcut_events("a", key::Code::KeyA, Modifiers::empty()));
        }
    }

    const FIELD_ONLY: Targets = Targets {
        field: true,
        selection: false,
    };

    #[test]
    fn a_request_is_answered_once() {
        let mut window = Window::new("Corbel");
        assert_eq!(window.ask(1, Task::Targets), Targets::default());
        window.events(&[Event::Mouse(mouse::Event::CursorMoved {
            position: Point::ORIGIN,
        })]);
        assert!(window.answers.is_empty());
    }

    #[test]
    fn the_focused_field_is_cut_copied_and_pasted() {
        let mut window = Window::new("Corbel");
        window.click(FIELD, 1);
        window.select_all();
        assert_eq!(window.ask(1, Task::Run(Action::Copy)), FIELD_ONLY);
        assert_eq!(window.clipboard.0.as_deref(), Some("Corbel"));
        assert_eq!(window.value, "Corbel");

        window.clipboard.0 = Some("Le Corbel".into());
        window.select_all();
        assert_eq!(window.ask(2, Task::Run(Action::Cut)), FIELD_ONLY);
        assert_eq!(window.clipboard.0.as_deref(), Some("Corbel"));
        assert_eq!(window.value, "");

        assert_eq!(window.ask(3, Task::Run(Action::Paste)), FIELD_ONLY);
        assert_eq!(window.value, "Corbel");
        // Ctrl is not left held down.
        window.events(&[Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("a".into()),
            modified_key: Key::Character("a".into()),
            physical_key: key::Physical::Code(key::Code::KeyA),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: Some("a".into()),
            repeat: false,
        })]);
        assert_eq!(window.value, "Corbela");
    }

    #[test]
    fn a_press_on_the_menu_bar_keeps_the_focus() {
        let mut window = Window::new("Corbel");
        window.click(FIELD, 1);
        window.click((300.0, 10.0), 1);
        assert_eq!(window.ask(1, Task::Targets), FIELD_ONLY);
        window.click(ELSEWHERE, 1);
        assert_eq!(window.ask(2, Task::Targets), Targets::default());
    }

    #[test]
    fn a_selected_text_is_copied() {
        let mut window = Window::new("Corbel");
        window.click(TEXT, 3);
        let selected = Targets {
            field: false,
            selection: true,
        };
        assert_eq!(window.ask(1, Task::Targets), selected);
        window.click((300.0, 10.0), 1);
        assert_eq!(window.ask(2, Task::Run(Action::Copy)), selected);
        assert_eq!(window.clipboard.0.as_deref(), Some("A text showing data"));
    }
}
