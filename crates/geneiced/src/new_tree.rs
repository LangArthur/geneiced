//! The "New tree" form: the tree's name and its root person.

use geneiced_core::{Person, PersonId, Sex};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{Id, button, column, container, radio, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use crate::theme;

pub const NAME_INPUT: Id = Id::new("new-tree-name");

#[derive(Debug, Clone)]
pub enum Message {
    Name(String),
    FirstNames(String),
    LastName(String),
    Sex(Sex),
    Submit,
    Cancel,
}

/// What the form asks the application to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Create { name: String, root: Box<Person> },
    Cancel,
}

#[derive(Debug, Clone, Default)]
pub struct Form {
    name: String,
    first_names: String,
    last_name: String,
    sex: Sex,
    /// Validation errors are only shown once the user tried to submit.
    show_errors: bool,
    submitting: bool,
}

impl Form {
    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Name(name) => self.name = name,
            Message::FirstNames(first_names) => self.first_names = first_names,
            Message::LastName(last_name) => self.last_name = last_name,
            Message::Sex(sex) => self.sex = sex,
            Message::Cancel => return Action::Cancel,
            Message::Submit => {
                if self.submitting {
                    return Action::None;
                }
                self.show_errors = true;
                if self.name_is_valid() {
                    self.submitting = true;
                    return Action::Create {
                        name: self.name.trim().to_owned(),
                        root: Box::new(self.root_person()),
                    };
                }
            }
        }
        Action::None
    }

    /// Lets the user try again after the creation failed.
    pub fn creation_failed(&mut self) {
        self.submitting = false;
    }

    fn name_is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }

    /// First names are typed in one field, separated by spaces. The identifier
    /// is assigned when the tree is created.
    fn root_person(&self) -> Person {
        Person {
            first_names: self
                .first_names
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            last_name: self.last_name.clone(),
            sex: self.sex,
            ..Person::new(PersonId::from_raw(1))
        }
        .normalized()
    }

    pub fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let field = |label: String, input: Element<'a, Message>| {
            column![text(label).size(14), input].spacing(4)
        };

        let name = text_input(&localizer.text(msg::NEW_TREE_NAME_PLACEHOLDER), &self.name)
            .id(NAME_INPUT)
            .on_input(Message::Name)
            .on_submit(Message::Submit)
            .padding(8);
        let mut name_field = field(localizer.text(msg::NEW_TREE_NAME), name.into());
        if self.show_errors && !self.name_is_valid() {
            name_field = name_field.push(
                text(localizer.text(msg::NEW_TREE_NAME_REQUIRED))
                    .size(13)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(theme.extended_palette().danger.base.color),
                    }),
            );
        }

        let first_names = text_input(
            &localizer.text(msg::PERSON_FIRST_NAMES_PLACEHOLDER),
            &self.first_names,
        )
        .on_input(Message::FirstNames)
        .on_submit(Message::Submit)
        .padding(8);
        let last_name = text_input("", &self.last_name)
            .on_input(Message::LastName)
            .on_submit(Message::Submit)
            .padding(8);
        let sexes = Sex::ALL.into_iter().fold(row![].spacing(16), |sexes, sex| {
            sexes.push(radio(
                localizer.sex_long(sex),
                sex,
                Some(self.sex),
                Message::Sex,
            ))
        });

        let create = button(text(localizer.text(msg::DIALOG_CREATE)))
            .style(button::primary)
            .padding([8, 16])
            .on_press_maybe((!self.submitting).then_some(Message::Submit));
        let cancel = button(text(localizer.text(msg::DIALOG_CANCEL)))
            .style(button::secondary)
            .padding([8, 16])
            .on_press(Message::Cancel);

        let content = column![
            text(localizer.text(msg::NEW_TREE_TITLE)).size(22),
            name_field,
            column![
                text(localizer.text(msg::NEW_TREE_ROOT_SECTION)).size(17),
                text(localizer.text(msg::NEW_TREE_ROOT_HELP)).size(13),
            ]
            .spacing(4),
            field(localizer.text(msg::PERSON_FIRST_NAMES), first_names.into()),
            field(localizer.text(msg::PERSON_LAST_NAME), last_name.into()),
            field(localizer.text(msg::PERSON_SEX), sexes.into()),
            row![space::horizontal(), cancel, create]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .spacing(16);

        container(content)
            .padding(24)
            .width(Length::Fixed(480.0))
            .style(theme::panel)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> Form {
        let mut form = Form::default();
        form.update(Message::Name("  Valbrume  ".into()));
        form.update(Message::FirstNames(" Aube   Line ".into()));
        form.update(Message::LastName(" Valbrume ".into()));
        form.update(Message::Sex(Sex::Female));
        form
    }

    #[test]
    fn submitting_creates_a_tree_with_its_root_person() {
        let mut form = filled();
        let Action::Create { name, root } = form.update(Message::Submit) else {
            panic!("the form should submit");
        };
        assert_eq!(name, "Valbrume");
        assert_eq!(root.first_names, ["Aube", "Line"]);
        assert_eq!(root.last_name, "Valbrume");
        assert_eq!(root.sex, Sex::Female);
    }

    #[test]
    fn the_tree_name_is_required() {
        let mut form = filled();
        form.update(Message::Name("   ".into()));
        assert_eq!(form.update(Message::Submit), Action::None);
        assert!(form.show_errors);
    }

    #[test]
    fn root_names_may_be_unknown() {
        let mut form = Form::default();
        form.update(Message::Name("Unknown roots".into()));
        let Action::Create { root, .. } = form.update(Message::Submit) else {
            panic!("the form should submit");
        };
        assert!(root.first_names.is_empty());
        assert!(root.last_name.is_empty());
        assert_eq!(root.sex, Sex::Unknown);
    }

    #[test]
    fn submitting_twice_creates_one_tree() {
        let mut form = filled();
        assert!(matches!(
            form.update(Message::Submit),
            Action::Create { .. }
        ));
        assert_eq!(form.update(Message::Submit), Action::None);
        form.creation_failed();
        assert!(matches!(
            form.update(Message::Submit),
            Action::Create { .. }
        ));
    }

    #[test]
    fn cancel_is_forwarded() {
        let mut form = filled();
        assert_eq!(form.update(Message::Cancel), Action::Cancel);
    }
}
