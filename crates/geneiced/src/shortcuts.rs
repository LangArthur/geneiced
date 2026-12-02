//! Keyboard shortcuts of the application.

use iced::keyboard::{Key, Modifiers, key::Named};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Undo,
    Redo,
    Save,
    /// Adds a parent to the selected person.
    AddParent,
    /// Closes the open menu, dialog or card.
    Escape,
    FocusNext,
    FocusPrevious,
    /// An arrow key without modifiers. `captured` tells whether a widget
    /// already used it, for example to move the cursor of a text field.
    Arrow {
        direction: Direction,
        captured: bool,
    },
}

/// The shortcut triggered by a key press, if any.
///
/// `captured` tells whether a widget (for example a text field being edited)
/// already handled the key press: only shortcuts that do not conflict with
/// text editing apply then.
pub fn shortcut(key: &Key, modifiers: Modifiers, captured: bool) -> Option<Shortcut> {
    let command = modifiers.command() && !modifiers.alt();
    match key.as_ref() {
        Key::Named(Named::Escape) => Some(Shortcut::Escape),
        Key::Named(
            named @ (Named::ArrowUp | Named::ArrowDown | Named::ArrowLeft | Named::ArrowRight),
        ) if modifiers.is_empty() => {
            let direction = match named {
                Named::ArrowUp => Direction::Up,
                Named::ArrowDown => Direction::Down,
                Named::ArrowLeft => Direction::Left,
                _ => Direction::Right,
            };
            Some(Shortcut::Arrow {
                direction,
                captured,
            })
        }
        Key::Named(Named::Tab) if !captured && !command => Some(if modifiers.shift() {
            Shortcut::FocusPrevious
        } else {
            Shortcut::FocusNext
        }),
        Key::Character(character) if command && !modifiers.shift() => {
            match character.to_ascii_lowercase().as_str() {
                "s" => Some(Shortcut::Save),
                "n" => Some(Shortcut::AddParent),
                "z" if !captured => Some(Shortcut::Undo),
                "y" if !captured => Some(Shortcut::Redo),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn char_key(c: &str) -> Key {
        Key::Character(c.into())
    }

    #[test]
    fn command_shortcuts() {
        let ctrl = Modifiers::CTRL;
        assert_eq!(shortcut(&char_key("z"), ctrl, false), Some(Shortcut::Undo));
        assert_eq!(shortcut(&char_key("y"), ctrl, false), Some(Shortcut::Redo));
        assert_eq!(shortcut(&char_key("S"), ctrl, false), Some(Shortcut::Save));
        assert_eq!(
            shortcut(&char_key("n"), ctrl, true),
            Some(Shortcut::AddParent)
        );
        assert_eq!(shortcut(&char_key("z"), Modifiers::empty(), false), None);
        assert_eq!(shortcut(&char_key("z"), ctrl | Modifiers::ALT, false), None);
        assert_eq!(shortcut(&char_key("q"), ctrl, false), None);
    }

    #[test]
    fn text_editing_keeps_its_keys() {
        let ctrl = Modifiers::CTRL;
        assert_eq!(shortcut(&char_key("z"), ctrl, true), None);
        assert_eq!(shortcut(&char_key("y"), ctrl, true), None);
        assert_eq!(shortcut(&char_key("s"), ctrl, true), Some(Shortcut::Save));
        assert_eq!(
            shortcut(&Key::Named(Named::Tab), Modifiers::empty(), true),
            None
        );
    }

    #[test]
    fn arrows_report_whether_a_widget_used_them() {
        assert_eq!(
            shortcut(&Key::Named(Named::ArrowLeft), Modifiers::empty(), true),
            Some(Shortcut::Arrow {
                direction: Direction::Left,
                captured: true
            })
        );
        assert_eq!(
            shortcut(&Key::Named(Named::ArrowDown), Modifiers::empty(), false),
            Some(Shortcut::Arrow {
                direction: Direction::Down,
                captured: false
            })
        );
        assert_eq!(
            shortcut(&Key::Named(Named::ArrowUp), Modifiers::SHIFT, false),
            None
        );
    }

    #[test]
    fn tab_moves_the_focus_both_ways() {
        let tab = Key::Named(Named::Tab);
        assert_eq!(
            shortcut(&tab, Modifiers::empty(), false),
            Some(Shortcut::FocusNext)
        );
        assert_eq!(
            shortcut(&tab, Modifiers::SHIFT, false),
            Some(Shortcut::FocusPrevious)
        );
        assert_eq!(
            shortcut(&Key::Named(Named::Escape), Modifiers::empty(), true),
            Some(Shortcut::Escape)
        );
    }
}
