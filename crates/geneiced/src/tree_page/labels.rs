//! Texts of the summary cards, and their heights. A last name too long for
//! a card is shortened with an ellipsis; first names are too, unless the
//! cards show every first name: those are never cut, the card growing
//! taller for them or their font getting smaller ([`LongNames`]). Measuring
//! text is costly, so texts are prepared once per person, for the cards
//! about to be drawn, and kept until the person, the language or the
//! display changes.

use std::collections::HashMap;
use std::path::Path;

use geneiced_core::{
    CardDisplay, EventKind, FamilyTree, LongNames, NameOrder, Operation, PersonId,
};
use geneiced_i18n::{Localizer, msg};
use geneiced_storage::pictures;
use iced::widget::image;
use iced::{Font, font};
use unicode_segmentation::UnicodeSegmentation;

use super::metrics;
use crate::measure::text_width;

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
    /// The lines of first names: the first of them, shortened with an
    /// ellipsis when too long; or every first name, never cut: on as many
    /// lines as needed (the card growing taller), or on one line in a
    /// smaller font ([`Self::first_names_size`]).
    pub first_names: Vec<String>,
    /// The font size of the first names: [`metrics::FIRST_NAMES_SIZE`], or
    /// smaller so that they fit on one line.
    pub first_names_size: f32,
    /// The title of nobility, on a line of its own under the first names.
    pub title: Option<String>,
    pub birth: String,
    /// The death, or that the person is alive.
    pub death: String,
    /// The thumbnail of the person's own picture.
    pub picture: Option<image::Handle>,
}

impl CardText {
    /// How much taller than [`metrics::CARD_HEIGHT`] the card is: the lines
    /// under the first names are drawn that much lower.
    pub fn extra_height(&self) -> f32 {
        extra_height(self.first_names.len())
    }
}

/// How much taller than [`metrics::CARD_HEIGHT`] a card with `lines` lines
/// of first names is.
pub fn extra_height(lines: usize) -> f32 {
    lines.saturating_sub(1) as f32 * metrics::FIRST_NAMES_LINE
}

/// Prepared card texts, by person, and the heights of the cards.
#[derive(Debug, Default)]
pub struct Labels {
    texts: HashMap<PersonId, CardText>,
    display: CardDisplay,
    /// Widths of the pieces of first names, measured once each.
    widths: Widths,
    /// The number of lines of first names of the persons whose card height
    /// was asked, while cards grow for them.
    lines: HashMap<PersonId, usize>,
}

impl Labels {
    /// Card texts written as `display` asks.
    pub fn new(display: CardDisplay) -> Self {
        Self {
            display,
            ..Self::default()
        }
    }

    pub fn get(&self, person: PersonId) -> Option<&CardText> {
        self.texts.get(&person)
    }

    /// Which name the cards draw first. The texts do not depend on it.
    pub fn name_order(&self) -> NameOrder {
        self.display.name_order
    }

    /// Forgets the texts, which depend on the language. Card heights do
    /// not: they are kept.
    pub fn clear(&mut self) {
        self.texts.clear();
    }

    /// Writes the cards as `display` asks. Returns whether card heights may
    /// have changed, so that the layout must be built again.
    pub fn set_display(&mut self, display: CardDisplay) -> bool {
        let before = self.display;
        self.display = display;
        if (display.all_first_names, display.long_names)
            == (before.all_first_names, before.long_names)
        {
            return false;
        }
        self.texts.clear();
        self.lines.clear();
        display.grows_cards() || before.grows_cards()
    }

    /// Whether `operations` change the height of a card: the first names of
    /// a person, while cards grow for them.
    pub fn heights_changed(&self, operations: &[Operation]) -> bool {
        self.display.grows_cards()
            && operations.iter().any(|operation| {
                matches!(operation, Operation::UpdatePerson { old, new }
                    if old.first_names != new.first_names)
            })
    }

    /// Forgets the texts of the persons changed by `operations`.
    pub fn invalidate(&mut self, operations: &[Operation]) {
        for operation in operations {
            match operation {
                Operation::InsertPerson(person) | Operation::RemovePerson(person) => {
                    self.texts.remove(&person.id);
                    self.lines.remove(&person.id);
                }
                Operation::UpdatePerson { new, .. } => {
                    self.texts.remove(&new.id);
                    self.lines.remove(&new.id);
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

    /// The height of the card of `person`, in layout units: taller than
    /// [`metrics::CARD_HEIGHT`] when every first name is shown on several
    /// lines. Measured once, and kept until the person changes.
    pub fn card_height(&mut self, tree: &FamilyTree, person: PersonId) -> f32 {
        if !self.display.grows_cards() {
            return metrics::CARD_HEIGHT;
        }
        let lines = match self.lines.get(&person) {
            Some(lines) => *lines,
            None => {
                let lines = tree
                    .person(person)
                    .map_or(1, |person| self.wrap(&person.first_names).len().max(1));
                self.lines.insert(person, lines);
                lines
            }
        };
        metrics::CARD_HEIGHT + extra_height(lines)
    }

    /// The height of the card of `person` once their texts are prepared
    /// (see [`Self::prepare`]), [`metrics::CARD_HEIGHT`] before.
    pub fn prepared_height(&self, person: PersonId) -> f32 {
        self.texts
            .get(&person)
            .map_or(metrics::CARD_HEIGHT, |texts| {
                metrics::CARD_HEIGHT + texts.extra_height()
            })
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
            let death = if person.alive {
                localizer.text(msg::CARD_ALIVE)
            } else {
                localizer.format(msg::CARD_DEATH, &[("date", date(EventKind::Death).into())])
            };
            let width = metrics::TEXT_WIDTH;
            let last_name = person.surname().map_or_else(unknown, str::to_owned);
            let all = self.display.all_first_names && !person.first_names.is_empty();
            let (first_names, first_names_size) = match (all, self.display.long_names) {
                (true, LongNames::GrowCard) => {
                    let lines = self.wrap(&person.first_names);
                    self.lines.insert(id, lines.len());
                    (lines, metrics::FIRST_NAMES_SIZE)
                }
                (true, LongNames::ShrinkText) => {
                    let all = person.first_names.join(" ");
                    let size = shrunk_size(&all, width, |text, size| {
                        text_width(text, size, Font::DEFAULT)
                    });
                    (vec![all], size)
                }
                (false, _) => {
                    let first = person.first_name().map_or_else(unknown, str::to_owned);
                    let line = fit(first, width, metrics::FIRST_NAMES_SIZE, Font::DEFAULT);
                    (vec![line], metrics::FIRST_NAMES_SIZE)
                }
            };
            let text = CardText {
                overview_name: fit(last_name.clone(), width, metrics::OVERVIEW_NAME_SIZE, BOLD),
                last_name: fit(last_name, width, metrics::NAME_SIZE, BOLD),
                first_names,
                first_names_size,
                title: person
                    .title()
                    .map(|title| fit(title.to_owned(), width, metrics::TITLE_SIZE, Font::DEFAULT)),
                birth: fit(
                    localizer.format(msg::CARD_BIRTH, &[("date", date(EventKind::Birth).into())]),
                    width,
                    metrics::DATE_SIZE,
                    Font::DEFAULT,
                ),
                death: fit(death, width, metrics::DATE_SIZE, Font::DEFAULT),
                picture: person.picture.as_ref().map(|picture| {
                    image::Handle::from_path(pictures::thumbnail_path(pictures_dir, picture))
                }),
            };
            self.texts.insert(id, text);
        }
    }

    /// `names` wrapped on the lines of a card, at least one.
    fn wrap(&mut self, names: &[String]) -> Vec<String> {
        let space = self.widths.space();
        let mut lines = wrap(names, metrics::TEXT_WIDTH, space, &mut |piece| {
            self.widths.of(piece)
        });
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }
}

/// Widths of the pieces of first names at [`metrics::FIRST_NAMES_SIZE`],
/// measured once each: first names repeat much among the persons of a tree.
#[derive(Debug, Default)]
struct Widths {
    pieces: HashMap<String, f32>,
    space: Option<f32>,
}

impl Widths {
    fn of(&mut self, piece: &str) -> f32 {
        if let Some(width) = self.pieces.get(piece) {
            return *width;
        }
        let width = text_width(piece, metrics::FIRST_NAMES_SIZE, Font::DEFAULT);
        self.pieces.insert(piece.to_owned(), width);
        width
    }

    /// The width of the space between two first names.
    fn space(&mut self) -> f32 {
        *self.space.get_or_insert_with(|| {
            let size = metrics::FIRST_NAMES_SIZE;
            text_width("x x", size, Font::DEFAULT) - text_width("xx", size, Font::DEFAULT)
        })
    }
}

/// The words of `names` on lines at most `max_width` wide, `width` giving
/// the width of a piece of text and `space` that of the space between two
/// words: a word goes on the current line while it fits, else it starts the
/// next one. A word wider than a line is broken after its hyphens, and a
/// part still too wide between its letters, so that nothing is ever cut.
fn wrap(
    names: &[String],
    max_width: f32,
    space: f32,
    width: &mut impl FnMut(&str) -> f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut line_width = 0.0;
    for word in names.iter().filter(|word| !word.is_empty()) {
        for (index, piece) in pieces(word, max_width, width).into_iter().enumerate() {
            let piece_width = width(&piece);
            // The parts of a broken word follow each other without a space.
            let mut gap = if index == 0 && !line.is_empty() {
                space
            } else {
                0.0
            };
            if !line.is_empty() && line_width + gap + piece_width > max_width {
                lines.push(std::mem::take(&mut line));
                line_width = 0.0;
                gap = 0.0;
            }
            if gap > 0.0 {
                line.push(' ');
            }
            line.push_str(&piece);
            line_width += gap + piece_width;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// `word` alone when it fits on a line, else its parts: split after each
/// hyphen, and the parts still too wide between letters (at least one
/// letter a part).
fn pieces(word: &str, max_width: f32, width: &mut impl FnMut(&str) -> f32) -> Vec<String> {
    if width(word) <= max_width {
        return vec![word.to_owned()];
    }
    let mut pieces = Vec::new();
    for part in word.split_inclusive('-') {
        if width(part) <= max_width {
            pieces.push(part.to_owned());
            continue;
        }
        let mut chunk = String::new();
        for letter in part.graphemes(true) {
            let longer = format!("{chunk}{letter}");
            if !chunk.is_empty() && width(&longer) > max_width {
                pieces.push(std::mem::take(&mut chunk));
                chunk.push_str(letter);
            } else {
                chunk = longer;
            }
        }
        if !chunk.is_empty() {
            pieces.push(chunk);
        }
    }
    pieces
}

/// The font size, at most [`metrics::FIRST_NAMES_SIZE`], at which `content`
/// fits on one line `max_width` wide, `width` giving its width at a size.
fn shrunk_size(content: &str, max_width: f32, width: impl Fn(&str, f32) -> f32) -> f32 {
    let mut size = metrics::FIRST_NAMES_SIZE;
    // Widths grow almost linearly with the size: a few steps are enough.
    for _ in 0..8 {
        let measured = width(content, size);
        if measured <= max_width {
            break;
        }
        size *= max_width / measured * 0.99;
    }
    size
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

    /// Ten units a letter, a space five: widths that need no font.
    fn letters(text: &str) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    fn wrapped(names: &[&str], max_width: f32) -> Vec<String> {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        wrap(&names, max_width, 5.0, &mut letters)
    }

    #[test]
    fn first_names_wrap_onto_lines_without_being_cut() {
        // Everything on one line when it fits ("Anne Marie": 90 + 5).
        assert_eq!(wrapped(&["Anne", "Marie"], 95.0), ["Anne Marie"]);
        // Else the next name starts a line.
        assert_eq!(
            wrapped(&["Anne", "Marie", "Jo", "Rozenn"], 100.0),
            ["Anne Marie", "Jo Rozenn"]
        );
        assert_eq!(wrapped(&["Anne", "Marie"], 60.0), ["Anne", "Marie"]);
        assert!(wrapped(&[], 100.0).is_empty());
    }

    #[test]
    fn a_first_name_wider_than_a_line_is_broken() {
        // After its hyphens first, the parts following each other without
        // a space.
        assert_eq!(
            wrapped(&["Jo", "Marie-Anne-Lou"], 80.0),
            ["Jo", "Marie-", "Anne-Lou"]
        );
        // Then between letters.
        assert_eq!(wrapped(&["Gwenaëlle"], 40.0), ["Gwen", "aëll", "e"]);
        // Every letter is kept, whatever the width.
        let broken = wrapped(&["Maëla-Rozenn", "Anne"], 25.0);
        assert_eq!(broken.concat(), "Maëla-RozennAnne");
        assert!(
            broken
                .iter()
                .all(|line| letters(line) <= 25.0 || line.chars().count() == 1)
        );
    }

    #[test]
    fn long_first_names_get_a_smaller_font_until_they_fit() {
        // Widths proportional to the size: 14 units a letter at size 14.
        let width = |text: &str, size: f32| text.chars().count() as f32 * size;
        assert_eq!(shrunk_size("Anne", 148.0, width), metrics::FIRST_NAMES_SIZE);
        let long = "Marie Joséphine Françoise Antoinette";
        let size = shrunk_size(long, 148.0, width);
        assert!(size < metrics::FIRST_NAMES_SIZE);
        assert!(width(long, size) <= 148.0);
        // Not much smaller than needed.
        assert!(width(long, size) > 140.0);
    }
}
