//! The "Save as" dialog: a copy of the open tree, saved in the library under
//! a new name, which then opens. The tree as it is stays unchanged.

use geneiced_i18n::{Localizer, msg};
use iced::widget::{Id, button, column, text, text_input};
use iced::{Element, Length};

use crate::modal::{self, Height};
use crate::theme;

pub const NAME_INPUT: Id = Id::new("save-as-name");
const WIDTH: f32 = 480.0;

#[derive(Debug, Clone)]
pub enum Message {
    Name(String),
    Save,
    Cancel,
}

/// What the dialog asks the application to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// Copy the tree under this name, then open the copy.
    Save(String),
    Cancel,
}

#[derive(Debug, Clone)]
pub struct Form {
    name: String,
    /// The name is empty: shown once the user tried to save.
    name_missing: bool,
    /// The copy is being written.
    busy: bool,
}

impl Form {
    /// The form for a copy of the tree named `tree_name`.
    pub fn new(l: &Localizer, tree_name: &str) -> Self {
        Self {
            name: l.format(msg::SAVE_AS_DEFAULT_NAME, &[("name", tree_name.into())]),
            name_missing: false,
            busy: false,
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Name(name) => {
                if !self.busy {
                    self.name = name;
                    self.name_missing = false;
                }
                Action::None
            }
            Message::Save => {
                if self.busy {
                    return Action::None;
                }
                let name = self.name.trim();
                if name.is_empty() {
                    self.name_missing = true;
                    return Action::None;
                }
                self.busy = true;
                Action::Save(name.to_owned())
            }
            Message::Cancel => Action::Cancel,
        }
    }

    /// The copy failed: the form can be used again.
    pub fn failed(&mut self) {
        self.busy = false;
    }

    /// Whether the copy is being written: the dialog stays until it is
    /// done, so that the copy that opens was not cancelled.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    pub fn view<'a>(&'a self, l: &'a Localizer) -> Element<'a, Message> {
        let mut name = text_input("", &self.name).id(NAME_INPUT).padding(8);
        if !self.busy {
            name = name.on_input(Message::Name).on_submit(Message::Save);
        }
        let mut body = column![
            text(l.text(msg::SAVE_AS_HELP)),
            column![
                text(l.text(msg::SAVE_AS_NAME)).size(14),
                name.width(Length::Fill)
            ]
            .spacing(6),
        ]
        .spacing(16);
        if self.name_missing {
            body = body.push(
                text(l.text(msg::SAVE_AS_NAME_REQUIRED))
                    .size(13)
                    .style(theme::error_text),
            );
        }
        let cancel = button(text(l.text(msg::DIALOG_CANCEL)))
            .style(button::secondary)
            .padding([8, 16])
            .on_press_maybe((!self.busy).then_some(Message::Cancel));
        let label = if self.busy {
            msg::SAVE_AS_BUSY
        } else {
            msg::SAVE_AS_SAVE
        };
        let save = button(text(l.text(label)))
            .style(button::primary)
            .padding([8, 16])
            .on_press_maybe((!self.busy).then_some(Message::Save));
        modal::frame(
            l.text(msg::SAVE_AS_TITLE),
            body,
            vec![cancel.into(), save.into()],
            WIDTH,
            Height::Contents,
        )
    }
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;

    use super::*;

    #[test]
    fn the_copy_is_named_after_the_tree() {
        let fr = Localizer::new(Language::French);
        let form = Form::new(&fr, "Famille Corbel");
        assert_eq!(form.name, "Famille Corbel (copie)");
    }

    #[test]
    fn a_name_is_required_and_trimmed() {
        let l = Localizer::new(Language::English);
        let mut form = Form::new(&l, "Corbel");
        form.update(Message::Name("   ".into()));
        assert_eq!(form.update(Message::Save), Action::None);
        assert!(form.name_missing);
        form.update(Message::Name("  Corbel 2 ".into()));
        assert!(!form.name_missing);
        assert_eq!(form.update(Message::Save), Action::Save("Corbel 2".into()));
        assert!(form.is_busy());
    }

    #[test]
    fn a_busy_form_waits_for_the_copy() {
        let l = Localizer::new(Language::English);
        let mut form = Form::new(&l, "Corbel");
        assert_eq!(
            form.update(Message::Save),
            Action::Save("Corbel (copy)".into())
        );
        assert_eq!(form.update(Message::Save), Action::None);
        form.update(Message::Name("Other".into()));
        assert_eq!(form.name, "Corbel (copy)");
        form.failed();
        assert!(!form.is_busy());
        assert_eq!(
            form.update(Message::Save),
            Action::Save("Corbel (copy)".into())
        );
    }
}
