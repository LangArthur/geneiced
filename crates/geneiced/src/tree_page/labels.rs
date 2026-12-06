//! Texts of the summary cards, shortened with an ellipsis when they do not
//! fit. Measuring text is costly, so texts are prepared once per person, for
//! the cards about to be drawn, and kept until the person or the language
//! changes.

use std::collections::HashMap;
use std::path::Path;

use geneiced_core::{EventKind, FamilyTree, Operation, PersonId};
use geneiced_i18n::{Localizer, msg};
use geneiced_storage::pictures;
use iced::advanced::text::{self, Paragraph as _};
use iced::widget::image;
use iced::{Font, Pixels, alignment, font};

use super::metrics;

type Paragraph = <iced::Renderer as text::Renderer>::Paragraph;

/// Font of the last name line.
pub const BOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};

/// The texts and picture of one summary card.
#[derive(Debug, Clone, PartialEq)]
pub struct CardText {
    pub last_name: String,
    /// The last name in a larger font, shown alone when zoomed out.
    pub overview_name: String,
    /// The first of the first names.
    pub first_name: String,
    pub birth: String,
    pub death: String,
    /// The thumbnail of the person's own picture.
    pub picture: Option<image::Handle>,
}

/// Prepared card texts, by person.
#[derive(Debug, Default)]
pub struct Labels {
    texts: HashMap<PersonId, CardText>,
}

impl Labels {
    pub fn get(&self, person: PersonId) -> Option<&CardText> {
        self.texts.get(&person)
    }

    pub fn clear(&mut self) {
        self.texts.clear();
    }

    /// Forgets the texts of the persons changed by `operations`.
    pub fn invalidate(&mut self, operations: &[Operation]) {
        for operation in operations {
            match operation {
                Operation::InsertPerson(person) | Operation::RemovePerson(person) => {
                    self.texts.remove(&person.id);
                }
                Operation::UpdatePerson { new, .. } => {
                    self.texts.remove(&new.id);
                }
                Operation::InsertEvent(event) | Operation::RemoveEvent(event) => {
                    for person in event.participants.iter() {
                        self.texts.remove(&person);
                    }
                }
                Operation::UpdateEvent { old, new } => {
                    for person in old.participants.iter().chain(new.participants.iter()) {
                        self.texts.remove(&person);
                    }
                }
                _ => {}
            }
        }
    }

    /// Prepares the texts of `persons` that are not ready yet.
    pub fn prepare(
        &mut self,
        persons: impl IntoIterator<Item = PersonId>,
        tree: &FamilyTree,
        localizer: &Localizer,
        pictures_dir: &Path,
    ) {
        for id in persons {
            if self.texts.contains_key(&id) {
                continue;
            }
            let Some(person) = tree.person(id) else {
                continue;
            };
            let unknown = || localizer.text(msg::UNKNOWN);
            let date = |kind| {
                tree.unique_event(id, kind)
                    .map_or_else(unknown, |event| localizer.date(&event.date))
            };
            let width = metrics::TEXT_WIDTH;
            let last_name = person.surname().map_or_else(unknown, str::to_owned);
            let text = CardText {
                overview_name: fit(last_name.clone(), width, metrics::OVERVIEW_NAME_SIZE, BOLD),
                last_name: fit(last_name, width, metrics::NAME_SIZE, BOLD),
                // Only the first of the first names fits a summary card.
                first_name: fit(
                    person.first_name().map_or_else(unknown, str::to_owned),
                    width,
                    metrics::FIRST_NAMES_SIZE,
                    Font::DEFAULT,
                ),
                birth: fit(
                    localizer.format(msg::CARD_BIRTH, &[("date", date(EventKind::Birth).into())]),
                    width,
                    metrics::DATE_SIZE,
                    Font::DEFAULT,
                ),
                death: fit(
                    localizer.format(msg::CARD_DEATH, &[("date", date(EventKind::Death).into())]),
                    width,
                    metrics::DATE_SIZE,
                    Font::DEFAULT,
                ),
                picture: person.picture.as_ref().map(|picture| {
                    image::Handle::from_path(pictures::thumbnail_path(pictures_dir, picture))
                }),
            };
            self.texts.insert(id, text);
        }
    }
}

/// Width of `content` on one line.
pub fn text_width(content: &str, size: f32, font: Font) -> f32 {
    Paragraph::with_text(text::Text {
        content,
        bounds: iced::Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

const ELLIPSIS: char = '…';

/// `content`, shortened with an ellipsis when it is wider than `max_width`.
pub fn fit(content: String, max_width: f32, size: f32, font: Font) -> String {
    if text_width(&content, size, font) <= max_width {
        return content;
    }
    let ends: Vec<usize> = content
        .char_indices()
        .map(|(index, _)| index)
        .skip(1)
        .collect();
    let shortened = |kept: usize| -> String {
        let end = if kept == 0 { 0 } else { ends[kept - 1] };
        let mut text = content[..end].trim_end().to_owned();
        text.push(ELLIPSIS);
        text
    };
    // Longest prefix that fits with the ellipsis, by binary search on the
    // number of characters kept.
    let (mut low, mut high) = (0, ends.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        if text_width(&shortened(middle), size, font) <= max_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    shortened(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_texts_are_kept_and_long_ones_shortened() {
        let short = "Valbrume".to_owned();
        assert_eq!(fit(short.clone(), 200.0, 14.0, Font::DEFAULT), short);

        let long = "Marie Joséphine Françoise Antoinette Gwenaëlle".to_owned();
        let fitted = fit(long.clone(), 150.0, 14.0, Font::DEFAULT);
        assert!(fitted.ends_with(ELLIPSIS));
        assert!(fitted.len() < long.len());
        assert!(long.starts_with(fitted.trim_end_matches(ELLIPSIS)));
        assert!(text_width(&fitted, 14.0, Font::DEFAULT) <= 150.0);

        // Even when nothing fits, the result is a valid string.
        let tiny = fit(long, 1.0, 14.0, Font::DEFAULT);
        assert_eq!(tiny, ELLIPSIS.to_string());
    }
}
