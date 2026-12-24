//! Editing a person, shared by the full card and the add-parent form.
//!
//! Fields are edited directly. The text being typed is kept as a draft and
//! saved when the field loses focus, when Enter or Tab is pressed, or when
//! the card closes; each saved field is one [`Change`]. The notes and the
//! descriptions and sources of events hold several lines (Enter starts a
//! new one), the description and source fields growing with their text.
//! Dates are typed as a qualifier and one or two numeric dates; places are
//! picked among the places of the tree, created, or kept as free text. The
//! other persons of an event are listed by name; a link opens a search
//! adding one. The partner of a marriage is shown the same way, a search
//! choosing them when the marriage has none. The other persons of a baptism
//! or a custom event can be linked to it, which shares it with them: they
//! are then listed above the other persons, under "Shared with". In the full
//! card, each parent can be removed, or replaced by a person chosen in a
//! search; the owner of the editor plans these changes.
//!
//! Until a field is saved, Ctrl+Z and Ctrl+Y undo and redo the steps typed
//! in it (see [`crate::text_history`]); once it shows its saved text again,
//! they are for the tree.

use std::collections::HashMap;
use std::fmt;
use std::time::Instant;

use geneiced_core::date_input::{self, DateInputError, DateMode};
use geneiced_core::search::fold;
use geneiced_core::warnings::copies_of;
use geneiced_core::{
    Ceremony, Change, CustomEventType, Date, Event, EventId, EventKind, EventPlace, EventRef,
    FamilyTree, KindInput, LifeEntry, NameIndex, Parents, PersonDraft, PersonId, PersonRecord,
    Place, PlaceId, PlaceInput, Sex,
};
use geneiced_i18n::{Localizer, MessageId, msg};
use iced::widget::{
    Column, Id, Row, button, column, container, mouse_area, row, rule, space, text, text_editor,
    text_input, tooltip,
};
use iced::{Alignment, Element, Length, Task};

use super::labels::BOLD;
use crate::check::check;
use crate::icons;
use crate::select::select;
use crate::text_history::{self, Edit, EditKind, TextHistory};
use crate::theme;

/// Place suggestions listed under a place being typed.
const MAX_PLACE_SUGGESTIONS: usize = 6;
/// Persons listed under the search adding a person to an event, or choosing
/// the partner of a marriage.
const MAX_PERSON_SUGGESTIONS: usize = 6;
const NOTES_HEIGHT: f32 = 96.0;

/// A field of the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    FirstNames,
    LastName,
    MarriedName,
    Nicknames,
    Professions,
    /// The title of nobility, shown for noble persons.
    Title,
    Notes,
    Date(EventRef),
    Place(EventRef),
    Description(EventRef),
    Source(EventRef),
    /// The name of a new custom type, for an event (`Some`) or for the event
    /// being added (`None`).
    NewType(Option<EventId>),
    /// The search of a person to add to the other persons of an event.
    Person(EventRef),
    /// The search choosing the partner of a marriage.
    Partner(EventId),
    /// The search choosing the person replacing this parent.
    Parent(PersonId),
}

impl Field {
    fn key(self) -> String {
        fn event(target: EventRef) -> String {
            match target {
                EventRef::Birth => "birth".to_owned(),
                EventRef::Death => "death".to_owned(),
                EventRef::Event(id) => format!("event-{}", id.raw()),
            }
        }
        match self {
            Field::FirstNames => "first-names".to_owned(),
            Field::LastName => "last-name".to_owned(),
            Field::MarriedName => "married-name".to_owned(),
            Field::Nicknames => "nicknames".to_owned(),
            Field::Professions => "professions".to_owned(),
            Field::Title => "title".to_owned(),
            Field::Notes => "notes".to_owned(),
            Field::Date(target) => format!("date-{}", event(target)),
            Field::Place(target) => format!("place-{}", event(target)),
            Field::Description(target) => format!("description-{}", event(target)),
            Field::Source(target) => format!("source-{}", event(target)),
            Field::NewType(None) => "new-type".to_owned(),
            Field::NewType(Some(id)) => format!("type-{}", id.raw()),
            Field::Person(target) => format!("person-{}", event(target)),
            Field::Partner(id) => format!("partner-event-{}", id.raw()),
            Field::Parent(id) => format!("parent-{}", id.raw()),
        }
    }

    /// Whether the field is the search of a person (an other person, a
    /// partner or a parent).
    fn is_person_search(self) -> bool {
        matches!(
            self,
            Field::Person(_) | Field::Partner(_) | Field::Parent(_)
        )
    }

    /// Whether the field is typed from scratch and closes once it is left
    /// (the name of a new type, the search of a person), even with nothing
    /// typed: its draft keeps it open.
    fn closes_when_left(self) -> bool {
        matches!(self, Field::NewType(_)) || self.is_person_search()
    }

    /// Identifier of the field's input.
    pub fn id(self) -> Id {
        Id::from(format!("editor-{}", self.key()))
    }

    /// Identifier of the second input of a date range.
    pub fn end_id(self) -> Id {
        Id::from(format!("editor-{}-end", self.key()))
    }

    /// Whether the field has a second input.
    fn is_date(self) -> bool {
        matches!(self, Field::Date(_))
    }

    /// Whether the field holds several lines, typed in a text editor.
    fn is_multiline(self) -> bool {
        matches!(
            self,
            Field::Notes | Field::Description(_) | Field::Source(_)
        )
    }
}

/// The type chosen in an event type list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeChoice {
    Kind(EventKind),
    /// A new custom type, named in a text field.
    Other,
}

#[derive(Debug, Clone)]
pub enum EditorMessage {
    Input(Field, String),
    /// The second date of a range.
    RangeEnd(EventRef, String),
    Submit(Field),
    Mode(EventRef, DateMode),
    Sex(Sex),
    Noble(bool),
    Alive(bool),
    /// A place suggestion was chosen.
    Suggestion(EventRef, PlaceInput),
    /// A type was chosen for an event, or for the event to add (`None`).
    Type(Option<EventId>, TypeChoice),
    /// The partner of a marriage was chosen in its search (`Some`) or
    /// removed (`None`).
    Partner(EventId, Option<PersonId>),
    /// The link opening the search choosing the partner of a marriage.
    OpenPartnerSearch(EventId),
    /// The "New person…" entry of the search of a partner: the owner of the
    /// editor opens the form of the new spouse.
    NewPartner(EventId),
    Ceremony(EventId, Option<Ceremony>),
    /// The link opening the search of a person to add to an event.
    OpenPersonSearch(EventRef),
    /// A person found by the search of an event was chosen.
    AddAssociate(EventRef, PersonId),
    /// The "New person…" entry of the search of a person to add to an
    /// event: the owner of the editor opens the form of the new person.
    NewAssociate(EventRef),
    RemoveAssociate(EventRef, PersonId),
    /// The link button of one of the other persons of a baptism or a custom
    /// event: the event becomes part of their life too.
    Link(EventId, PersonId),
    /// The unlink button of a person the event is shared with: they become
    /// one of its other persons again.
    Unlink(EventId, PersonId),
    /// The "×" of a person the event is shared with.
    RemoveLinked(EventId, PersonId),
    /// The button opening the search of the person replacing a parent.
    OpenParentSearch(PersonId),
    /// The person replacing the parent `old` was chosen in its search.
    ReplaceParent {
        old: PersonId,
        new: PersonId,
    },
    /// The "×" of a parent.
    RemoveParent(PersonId),
    /// The name of a person was clicked: the owner of the editor shows
    /// them.
    ShowPerson(PersonId),
    /// The pointer entered (`true`) or left the suggestions listed under a
    /// field.
    SuggestionsPointer(Field, bool),
    RemoveEvent(EventRef),
    /// The Merge button of a copy of an event: the other copies are merged
    /// into it.
    MergeDuplicates(EventId),
    /// An action in a field of several lines: the notes, a description or
    /// a source.
    Text(Field, text_editor::Action),
    ChoosePicture,
    RemovePicture,
}

/// Where the editor reads names of places and event types: the tree, and
/// the records created in the add-parent form.
#[derive(Debug, Clone, Copy)]
pub struct Lookup<'a> {
    pub tree: &'a FamilyTree,
    pub draft: Option<&'a PersonDraft>,
    /// The names searched to add a person to an event.
    pub names: &'a NameIndex,
}

impl<'a> Lookup<'a> {
    pub fn place(&self, id: PlaceId) -> Option<&'a Place> {
        match self.draft {
            Some(draft) => draft.place(self.tree, id),
            None => self.tree.place(id),
        }
    }

    fn places(&self) -> Vec<&'a Place> {
        let mut places: Vec<&Place> = self.tree.places().collect();
        if let Some(draft) = self.draft {
            places.extend(draft.new_places());
        }
        places
    }

    fn event_types(&self) -> Vec<&'a CustomEventType> {
        let mut types: Vec<&CustomEventType> = self.tree.event_types().collect();
        if let Some(draft) = self.draft {
            types.extend(draft.new_event_types());
        }
        types.sort_by_cached_key(|event_type| (fold(&event_type.name), event_type.id));
        types
    }

    /// The persons matching `query` who can be added to the other persons
    /// of an event (a birth or death not recorded yet has none), best
    /// matches first.
    fn persons_for(&self, record: &PersonRecord, target: EventRef, query: &str) -> Vec<PersonId> {
        let event = record.event(target);
        self.names
            .search_where(query, MAX_PERSON_SUGGESTIONS, |person| {
                person != record.person.id && !event.is_some_and(|event| event.involves(person))
            })
            .persons
    }

    /// The partners of the record's person, the latest first: for a draft,
    /// the persons of the tree it will be a partner of.
    fn known_partners(&self, record: &PersonRecord) -> Vec<PersonId> {
        match self.draft {
            Some(draft) => draft.partners().to_vec(),
            None => self.tree.partners_by_recency(record.person.id),
        }
    }

    /// The persons who can become the partner of the marriage `id`: when
    /// nothing is typed, the known partners, the latest first; else the
    /// persons matching `query`, the known partners first. The person and
    /// the current partner are left out.
    fn partners_for(&self, record: &PersonRecord, id: EventId, query: &str) -> Vec<PersonId> {
        let owner = record.person.id;
        let current = record
            .event(EventRef::Event(id))
            .and_then(|event| event.participants.others(owner).next());
        let allowed = |person: PersonId| person != owner && Some(person) != current;
        let known = self.known_partners(record);
        if query.trim().is_empty() {
            return known
                .into_iter()
                .filter(|person| allowed(*person))
                .take(MAX_PERSON_SUGGESTIONS)
                .collect();
        }
        let mut found = self
            .names
            .search_where(query, MAX_PERSON_SUGGESTIONS, |person| {
                allowed(person) && known.contains(&person)
            })
            .persons;
        found.extend(
            self.names
                .search_where(query, MAX_PERSON_SUGGESTIONS, |person| {
                    allowed(person) && !known.contains(&person)
                })
                .persons,
        );
        found.truncate(MAX_PERSON_SUGGESTIONS);
        found
    }

    /// The persons matching `query` who can replace a parent of the record's
    /// person: neither one of their parents, nor the person or one of their
    /// descendants, who would become their own ancestor.
    fn parents_for(&self, record: &PersonRecord, query: &str) -> Vec<PersonId> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        let person = record.person.id;
        let parents = self.tree.parents(person);
        let descendants = self.tree.descendants_and_self(person);
        self.names
            .search_where(query, MAX_PERSON_SUGGESTIONS, |candidate| {
                !parents.contains(candidate) && !descendants.contains(&candidate)
            })
            .persons
    }

    /// Whether the search of a partner ends with "New person…": not in a
    /// form, whose own person is not saved yet.
    fn offers_new_person(&self) -> bool {
        self.draft.is_none()
    }

    /// The number of entries listed under the search of a person to add to
    /// `target`, "New person…" included.
    fn person_entries(&self, record: &PersonRecord, target: EventRef, query: &str) -> usize {
        self.persons_for(record, target, query).len() + usize::from(self.offers_new_person())
    }

    /// The number of entries listed under the search of the partner of the
    /// marriage `id`, "New person…" included.
    fn partner_entries(&self, record: &PersonRecord, id: EventId, query: &str) -> usize {
        self.partners_for(record, id, query).len() + usize::from(self.offers_new_person())
    }

    pub fn place_name(&self, place: &EventPlace) -> String {
        match place {
            EventPlace::Record(id) => self
                .place(*id)
                .map(|place| place.name.clone())
                .unwrap_or_default(),
            EventPlace::FreeText(text) => text.clone(),
        }
    }
}

/// A suggestion listed under a place being typed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Suggestion {
    Existing(PlaceId, String),
    New(String),
    FreeText(String),
}

impl Suggestion {
    fn input(&self) -> PlaceInput {
        match self {
            Suggestion::Existing(id, _) => PlaceInput::Existing(*id),
            Suggestion::New(name) => PlaceInput::New(name.clone()),
            Suggestion::FreeText(text) => PlaceInput::FreeText(text.clone()),
        }
    }
}

/// Suggestions for a typed place: the place with exactly this name or a new
/// place first (the choice made by Enter or by leaving the field), then the
/// places whose name contains the text, then the text as a one-off place.
fn suggestions(places: &[&Place], query: &str) -> Vec<Suggestion> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let folded = fold(query);
    let mut matches: Vec<(u8, String, &Place)> = places
        .iter()
        .filter_map(|place| {
            let name = fold(&place.name);
            let rank = if name == folded {
                0
            } else if name.starts_with(&folded) {
                1
            } else if name.contains(&folded) {
                2
            } else {
                return None;
            };
            Some((rank, name, *place))
        })
        .collect();
    matches.sort_by(|a, b| (a.0, &a.1, a.2.id).cmp(&(b.0, &b.1, b.2.id)));
    let mut list = Vec::new();
    let exact = matches.first().filter(|(rank, ..)| *rank == 0).map(|m| m.2);
    match exact {
        Some(place) => list.push(Suggestion::Existing(place.id, place.name.clone())),
        None => list.push(Suggestion::New(query.to_owned())),
    }
    list.extend(
        matches
            .iter()
            .filter(|(rank, ..)| *rank > 0)
            .take(MAX_PLACE_SUGGESTIONS)
            .map(|(_, _, place)| Suggestion::Existing(place.id, place.name.clone())),
    );
    list.push(Suggestion::FreeText(query.to_owned()));
    list
}

/// The texts of a field: for a date, its qualifier and dates.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Texts {
    text: String,
    /// The second date of a range.
    end: String,
    mode: DateMode,
}

impl Texts {
    /// The text of a field other than a date.
    fn plain(text: String) -> Self {
        Self {
            text,
            end: String::new(),
            mode: DateMode::Exact,
        }
    }
}

/// Where the cursor of the field being typed is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Caret {
    /// In a one-line input, counted in graphemes like the cursor of iced's
    /// text input; `end` for the second date of a range.
    Line { end: bool, index: usize },
    /// In a field of several lines.
    Lines(text_editor::Cursor),
}

/// What Ctrl+Z or Ctrl+Y did in the field being typed.
#[derive(Debug, Clone, PartialEq)]
pub enum TypingStep {
    /// A step of the typing was undone or redone. The cursor of a one-line
    /// input is to be put back at the given place of the input.
    Done(Option<(Id, usize)>),
    /// The typing cannot be undone or redone further: nothing changed.
    Exhausted,
    /// No typing is left to undo or redo: the undo or redo is for the tree.
    Tree,
}

/// Text typed in a field and not saved yet.
#[derive(Debug, Clone)]
struct Draft {
    field: Field,
    text: String,
    /// The second date of a range.
    end: String,
    mode: DateMode,
    /// The texts of the field when the typing started: there is nothing to
    /// save while it shows them again.
    saved: Texts,
    /// Where the last edit left the cursor of a one-line input.
    caret: Option<Caret>,
    /// The states of the field before each step typed, and where its cursor
    /// was, to undo and redo the typing until the field is saved.
    history: TextHistory<(Texts, Caret), Caret>,
}

impl Draft {
    fn new(field: Field, saved: Texts) -> Self {
        Self {
            field,
            text: saved.text.clone(),
            end: saved.end.clone(),
            mode: saved.mode,
            saved,
            caret: None,
            history: TextHistory::default(),
        }
    }

    /// The texts of a one-line field.
    fn texts(&self) -> Texts {
        Texts {
            text: self.text.clone(),
            end: self.end.clone(),
            mode: self.mode,
        }
    }

    fn set_texts(&mut self, texts: Texts) {
        self.text = texts.text;
        self.end = texts.end;
        self.mode = texts.mode;
    }

    /// Where the cursor of a one-line input is thought to be.
    fn line_caret(&self) -> Caret {
        self.caret.unwrap_or(Caret::Line {
            end: false,
            index: text_history::grapheme_count(&self.text),
        })
    }

    /// Records an edit of a one-line input made at `now`, after which it
    /// shows `text` (`end`: the second date of a range).
    fn type_line(&mut self, end: bool, text: String, now: Instant) {
        let shown = if end { &self.end } else { &self.text };
        let hint = match self.caret {
            Some(Caret::Line { end: input, index }) if input == end => Some(index),
            _ => None,
        };
        if let Some(edit) = text_history::line_edit(shown, &text, hint) {
            let caret = |index| Caret::Line { end, index };
            let (start, after) = (caret(edit.start), caret(edit.end));
            let before = (self.texts(), start);
            let edit = Edit {
                kind: edit.kind,
                start,
                end: after,
            };
            self.history.record(|| before, edit, now);
            self.caret = Some(after);
        }
        if end {
            self.end = text;
        } else {
            self.text = text;
        }
    }

    /// The input of a date still to be typed, `true` for the second one of
    /// a range: the first one while it is empty, then the second one of a
    /// range. `None` once every input of the date holds something.
    fn missing_input(&self) -> Option<bool> {
        if self.text.trim().is_empty() {
            Some(false)
        } else if self.mode.is_range() && self.end.trim().is_empty() {
            Some(true)
        } else {
            None
        }
    }

    /// Changes the qualifier of a date, a step of its own.
    fn choose_mode(&mut self, mode: DateMode, now: Instant) {
        if mode == self.mode {
            return;
        }
        let start = self.line_caret();
        // A range is completed in its second input, once its first one
        // holds something.
        let end = mode.is_range() && !self.text.trim().is_empty();
        let after = Caret::Line {
            end,
            index: text_history::grapheme_count(if end { &self.end } else { &self.text }),
        };
        let before = (self.texts(), start);
        let edit = Edit {
            kind: EditKind::Replacing,
            start,
            end: after,
        };
        self.history.record(|| before, edit, now);
        self.caret = Some(after);
        self.mode = mode;
    }
}

/// A date that could not be saved: what was typed, and why.
#[derive(Debug, Clone)]
struct Rejected {
    draft: Draft,
    error: DateInputError,
}

/// Why the date being typed cannot exist, as soon as one of its fields is
/// written in full (see [`date_input::impossible`]): told while it is typed,
/// before it is saved.
fn impossible_draft(draft: &Draft) -> Option<DateInputError> {
    date_input::impossible(&draft.text).or_else(|| {
        if draft.mode.is_range() {
            date_input::impossible(&draft.end)
        } else {
            None
        }
    })
}

/// What the editor asks its owner to do.
#[derive(Debug, Default)]
pub struct EditorOutput {
    /// Changes to apply, in order.
    pub changes: Vec<Change>,
    pub choose_picture: bool,
    /// An input to focus.
    pub focus: Option<Id>,
    /// The marriage whose "New person…" entry was chosen: its owner opens
    /// the form of the new spouse.
    pub new_partner: Option<EventId>,
    /// The event whose search of a person had its "New person…" entry
    /// chosen: its owner opens the form of the new person.
    pub new_associate: Option<EventRef>,
    /// A parent to remove or replace, which the owner plans.
    pub parent_change: Option<ParentChange>,
}

/// A change of the parents of the editor's person, for them only: their
/// full siblings keep their parents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentChange {
    Remove(PersonId),
    Replace { old: PersonId, new: PersonId },
}

impl EditorOutput {
    pub fn task<T: Send + 'static>(&self) -> Task<T> {
        self.focus
            .clone()
            .map_or_else(Task::none, iced::widget::operation::focus)
    }
}

/// The state of an editor: the field being typed and the dates that could
/// not be saved.
#[derive(Debug)]
pub struct Editor {
    draft: Option<Draft>,
    /// The dates that could not be saved, in the order they were refused.
    /// Each stays in its field with its error, typed or not, until it is
    /// typed again, its event is removed or the editor closes: typing in
    /// another field never loses it.
    rejected: Vec<Rejected>,
    /// The place suggestion chosen with the arrow keys.
    highlighted: usize,
    /// The type list whose "Other…" entry was chosen.
    naming_type: Option<Option<EventId>>,
    /// The open search of a person ([`Field::Person`] or
    /// [`Field::Partner`]).
    person_search: Option<Field>,
    /// The field whose suggestions are under the pointer: a press there
    /// takes the focus away from the field without leaving it, since the
    /// suggestion is chosen when the button is released.
    pointer_on_suggestions: Option<Field>,
    /// The texts of the fields of several lines shown for the record (see
    /// [`multiline_fields`]), the one being typed included.
    texts: HashMap<Field, text_editor::Content>,
    /// Shown by a field of several lines whose text is not prepared, which
    /// [`Editor::refresh`] prevents.
    blank: text_editor::Content,
}

impl Editor {
    pub fn new(record: &PersonRecord) -> Self {
        let mut editor = Self {
            draft: None,
            rejected: Vec::new(),
            highlighted: 0,
            naming_type: None,
            person_search: None,
            pointer_on_suggestions: None,
            texts: HashMap::new(),
            blank: text_editor::Content::new(),
        };
        editor.sync_texts(record);
        editor
    }

    /// The field being typed, if any.
    pub fn editing(&self) -> Option<Field> {
        self.draft.as_ref().map(|draft| draft.field)
    }

    /// Follows changes of the record, made by the editor or elsewhere (undo,
    /// redo...).
    pub fn refresh(&mut self, record: &PersonRecord) {
        self.sync_texts(record);
        // The search of an event that is gone closes, and so does the search
        // of a partner once the event has one or is no longer a marriage.
        let stale = match self.person_search {
            Some(Field::Person(target @ EventRef::Event(_))) => record.event(target).is_none(),
            Some(Field::Partner(id)) => record.event(EventRef::Event(id)).is_none_or(|event| {
                !event.kind.has_partner() || !event.participants.is_only(record.person.id)
            }),
            _ => false,
        };
        if stale {
            self.close_person_search();
        }
        // The refused date of an event that is gone goes with it.
        self.rejected.retain(|rejected| match rejected.draft.field {
            Field::Date(target @ EventRef::Event(_)) => record.event(target).is_some(),
            _ => true,
        });
    }

    /// Closes the search replacing a parent who is no longer one of
    /// `parents` (after an undo, for example).
    pub fn refresh_parents(&mut self, parents: &Parents) {
        if let Some(Field::Parent(parent)) = self.person_search
            && !parents.contains(parent)
        {
            self.close_person_search();
        }
    }

    /// Prepares the texts of the fields of several lines shown for `record`
    /// with their saved texts, except the one being typed, and forgets the
    /// others.
    fn sync_texts(&mut self, record: &PersonRecord) {
        let editing = self.editing();
        let fields = multiline_fields(record);
        self.texts
            .retain(|field, _| Some(*field) == editing || fields.contains(field));
        for field in fields {
            if Some(field) == editing {
                continue;
            }
            let saved = saved_text(record, field);
            let current = self
                .texts
                .get(&field)
                .map(|content| one_line_ending(&content.text()));
            if current.as_deref() != Some(one_line_ending(&saved).as_str()) {
                self.texts
                    .insert(field, text_editor::Content::with_text(&saved));
            }
        }
    }

    /// The text typed in a field of several lines.
    fn text_of(&self, field: Field) -> String {
        self.texts
            .get(&field)
            .map_or_else(String::new, |content| one_line_ending(&content.text()))
    }

    /// Closes the search of a person (to add to an event, or the partner of
    /// a marriage), choosing nobody. Returns `false` when no search is open.
    pub fn close_person_search(&mut self) -> bool {
        let Some(field) = self.person_search.take() else {
            return false;
        };
        if self.editing() == Some(field) {
            self.draft = None;
        }
        true
    }

    /// Closes the search of a person in `field`, if it is the one open.
    fn close_search_of(&mut self, field: Field) {
        if self.person_search == Some(field) {
            self.close_person_search();
        }
    }

    /// A task checking whether the field being typed still has the focus;
    /// `on_result` builds the message reporting it.
    pub fn focus_check<T: Send + 'static>(
        &self,
        on_result: impl Fn(Field, bool) -> T + Send + Clone + 'static,
    ) -> Task<T> {
        let Some(field) = self.editing() else {
            return Task::none();
        };
        if self.pointer_on_suggestions == Some(field) {
            // The press chooses one of its suggestions.
            return Task::none();
        }
        let check = iced::widget::operation::is_focused(field.id());
        if field.is_date() {
            check.then(move |focused| {
                let on_result = on_result.clone();
                iced::widget::operation::is_focused(field.end_id())
                    .map(move |end_focused| on_result(field, focused || end_focused))
            })
        } else {
            check.map(move |focused| on_result(field, focused))
        }
    }

    /// Moves the highlighted place suggestion. Returns `false` when no
    /// suggestion is listed.
    pub fn move_highlight(
        &mut self,
        down: bool,
        record: &PersonRecord,
        lookup: Lookup<'_>,
    ) -> bool {
        let Some(draft) = self.draft.as_ref() else {
            return false;
        };
        let count = suggestion_count(draft, record, lookup);
        if count == 0 {
            return false;
        }
        self.highlighted = if down {
            (self.highlighted + 1).min(count - 1)
        } else {
            self.highlighted.saturating_sub(1)
        };
        true
    }

    pub fn update(
        &mut self,
        message: EditorMessage,
        record: &PersonRecord,
        lookup: Lookup<'_>,
    ) -> EditorOutput {
        self.update_at(message, record, lookup, Instant::now())
    }

    /// [`Editor::update`] at `now`, which decides the steps of the typing.
    fn update_at(
        &mut self,
        message: EditorMessage,
        record: &PersonRecord,
        lookup: Lookup<'_>,
        now: Instant,
    ) -> EditorOutput {
        let mut output = EditorOutput::default();
        match message {
            EditorMessage::Input(field, text) => {
                self.switch_to(field, record, lookup, &mut output);
                if field.is_person_search() {
                    self.person_search = Some(field);
                }
                if let Some(draft) = &mut self.draft {
                    draft.type_line(false, text, now);
                }
                // A list that disappears under the pointer reports no exit.
                if self
                    .draft
                    .as_ref()
                    .is_none_or(|draft| suggestion_count(draft, record, lookup) == 0)
                {
                    self.pointer_on_suggestions = None;
                }
                self.highlighted = 0;
                self.forget_rejected(field);
            }
            EditorMessage::RangeEnd(target, text) => {
                let field = Field::Date(target);
                self.switch_to(field, record, lookup, &mut output);
                if let Some(draft) = &mut self.draft {
                    draft.type_line(true, text, now);
                }
                self.forget_rejected(field);
            }
            EditorMessage::Submit(Field::Person(target)) => {
                // Enter chooses the highlighted entry, and an empty search
                // closes; leaving the field adds nobody.
                if let Some(draft) = self.draft_of(Field::Person(target)) {
                    let found = lookup.persons_for(record, target, &draft.text);
                    let count = lookup.person_entries(record, target, &draft.text);
                    let index = self.highlighted.min(count.saturating_sub(1));
                    if let Some(person) = found.get(index) {
                        output.changes.push(Change::AddAssociate(target, *person));
                        self.close_person_search();
                    } else if draft.text.trim().is_empty() {
                        self.close_person_search();
                    } else if count > 0 {
                        output.new_associate = Some(target);
                        self.close_person_search();
                    }
                }
            }
            EditorMessage::Submit(Field::Partner(id)) => {
                // Enter chooses the highlighted entry; with none listed, an
                // empty search closes.
                if let Some(draft) = self.draft_of(Field::Partner(id)) {
                    let found = lookup.partners_for(record, id, &draft.text);
                    let count = lookup.partner_entries(record, id, &draft.text);
                    let empty = draft.text.trim().is_empty();
                    let index = self.highlighted.min(count.saturating_sub(1));
                    if let Some(person) = found.get(index) {
                        output.changes.push(Change::Partner(id, Some(*person)));
                        self.close_person_search();
                    } else if count > 0 {
                        output.new_partner = Some(id);
                        self.close_person_search();
                    } else if empty {
                        self.close_person_search();
                    }
                }
            }
            EditorMessage::Submit(Field::Parent(old)) => {
                // Enter chooses the highlighted person, and an empty search
                // closes.
                if let Some(draft) = self.draft_of(Field::Parent(old)) {
                    let found = lookup.parents_for(record, &draft.text);
                    let index = self.highlighted.min(found.len().saturating_sub(1));
                    if let Some(new) = found.get(index) {
                        output.parent_change = Some(ParentChange::Replace { old, new: *new });
                        self.close_person_search();
                    } else if draft.text.trim().is_empty() {
                        self.close_person_search();
                    }
                }
            }
            EditorMessage::Submit(field) => {
                if self.editing() == Some(field) {
                    output.changes.extend(self.commit(record, lookup));
                }
            }
            EditorMessage::Mode(target, mode) => {
                let field = Field::Date(target);
                self.switch_to(field, record, lookup, &mut output);
                self.forget_rejected(field);
                let missing = self.draft.as_mut().and_then(|draft| {
                    draft.choose_mode(mode, now);
                    draft.missing_input()
                });
                match missing {
                    // Saving now would give an unknown date and lose the
                    // qualifier: it waits for the date to be typed.
                    Some(end) => {
                        output.focus = Some(if end { field.end_id() } else { field.id() });
                    }
                    None => output.changes.extend(self.commit(record, lookup)),
                }
            }
            EditorMessage::Sex(sex) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::Sex(sex));
            }
            EditorMessage::Noble(noble) => {
                if !noble && self.editing() == Some(Field::Title) {
                    // The title being typed goes with the nobility.
                    self.draft = None;
                } else {
                    output.changes.extend(self.commit(record, lookup));
                }
                output.changes.push(Change::Noble(noble));
                if noble && !record.person.is_noble() {
                    output.focus = Some(Field::Title.id());
                }
            }
            EditorMessage::Alive(alive) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::Alive(alive));
            }
            EditorMessage::Suggestion(target, input) => {
                if self.editing() == Some(Field::Place(target)) {
                    self.draft = None;
                } else {
                    output.changes.extend(self.commit(record, lookup));
                }
                output.changes.push(Change::Place(target, input));
            }
            EditorMessage::Type(target, TypeChoice::Kind(kind)) => {
                output.changes.extend(self.commit(record, lookup));
                self.naming_type = None;
                output.changes.push(match target {
                    Some(id) => Change::Kind(id, KindInput::Existing(kind)),
                    None => Change::AddEvent(KindInput::Existing(kind)),
                });
            }
            EditorMessage::Type(target, TypeChoice::Other) => {
                output.changes.extend(self.commit(record, lookup));
                self.naming_type = Some(target);
                output.focus = Some(Field::NewType(target).id());
            }
            EditorMessage::Partner(id, partner) => {
                let field = Field::Partner(id);
                if self.editing() != Some(field) {
                    output.changes.extend(self.commit(record, lookup));
                }
                self.close_search_of(field);
                output.changes.push(Change::Partner(id, partner));
            }
            EditorMessage::OpenPartnerSearch(id) => {
                self.open_person_search(Field::Partner(id), record, lookup, &mut output);
            }
            EditorMessage::NewPartner(id) => {
                let field = Field::Partner(id);
                if self.editing() != Some(field) {
                    output.changes.extend(self.commit(record, lookup));
                }
                self.close_search_of(field);
                output.new_partner = Some(id);
            }
            EditorMessage::Ceremony(id, ceremony) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::Ceremony(id, ceremony));
            }
            EditorMessage::OpenPersonSearch(target) => {
                self.open_person_search(Field::Person(target), record, lookup, &mut output);
            }
            EditorMessage::AddAssociate(target, person) => {
                if self.editing() != Some(Field::Person(target)) {
                    output.changes.extend(self.commit(record, lookup));
                }
                self.close_person_search();
                output.changes.push(Change::AddAssociate(target, person));
            }
            EditorMessage::NewAssociate(target) => {
                let field = Field::Person(target);
                if self.editing() != Some(field) {
                    output.changes.extend(self.commit(record, lookup));
                }
                self.close_search_of(field);
                output.new_associate = Some(target);
            }
            EditorMessage::RemoveAssociate(target, person) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::RemoveAssociate(target, person));
            }
            EditorMessage::Link(id, person) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::Link(id, person));
            }
            EditorMessage::Unlink(id, person) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::Unlink(id, person));
            }
            EditorMessage::RemoveLinked(id, person) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::RemoveLinked(id, person));
            }
            EditorMessage::OpenParentSearch(old) => {
                self.open_person_search(Field::Parent(old), record, lookup, &mut output);
            }
            EditorMessage::ReplaceParent { old, new } => {
                let field = Field::Parent(old);
                if self.editing() != Some(field) {
                    output.changes.extend(self.commit(record, lookup));
                }
                self.close_search_of(field);
                output.parent_change = Some(ParentChange::Replace { old, new });
            }
            EditorMessage::RemoveParent(old) => {
                output.changes.extend(self.commit(record, lookup));
                self.close_search_of(Field::Parent(old));
                output.parent_change = Some(ParentChange::Remove(old));
            }
            // Handled by the owner of the editor.
            EditorMessage::ShowPerson(_) => {}
            EditorMessage::SuggestionsPointer(field, inside) => {
                if inside {
                    self.pointer_on_suggestions = Some(field);
                } else if self.pointer_on_suggestions == Some(field) {
                    self.pointer_on_suggestions = None;
                }
            }
            EditorMessage::RemoveEvent(target) => {
                let id = event_id(target);
                let about_it = self.draft.as_ref().is_some_and(|draft| {
                    matches!(draft.field,
                        Field::Date(t) | Field::Place(t) | Field::Description(t)
                        | Field::Source(t) | Field::Person(t)
                        if t == target)
                        || draft.field == Field::NewType(id)
                        || matches!(draft.field, Field::Partner(event) if Some(event) == id)
                });
                if about_it {
                    self.draft = None;
                } else {
                    output.changes.extend(self.commit(record, lookup));
                }
                self.forget_rejected(Field::Date(target));
                self.close_search_of(Field::Person(target));
                if let Some(id) = id {
                    self.close_search_of(Field::Partner(id));
                }
                output.changes.push(Change::RemoveEvent(target));
            }
            EditorMessage::MergeDuplicates(id) => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::MergeDuplicates(id));
            }
            EditorMessage::Text(field, action) => {
                if action.is_edit() {
                    self.switch_to(field, record, lookup, &mut output);
                }
                let content = self
                    .texts
                    .entry(field)
                    .or_insert_with(|| text_editor::Content::with_text(&saved_text(record, field)));
                let kind = match &action {
                    text_editor::Action::Edit(edit) => Some(lines_edit_kind(edit)),
                    _ => None,
                };
                let draft = self.draft.as_mut().filter(|draft| draft.field == field);
                if let (Some(kind), Some(draft)) = (kind, draft) {
                    let cursor = content.cursor();
                    let selected = cursor
                        .selection
                        .is_some_and(|selection| selection != cursor.position);
                    let before = content.text();
                    content.perform(action);
                    if content.text() != before {
                        let start = Caret::Lines(cursor);
                        let edit = Edit {
                            kind: if selected { EditKind::Replacing } else { kind },
                            start,
                            end: Caret::Lines(content.cursor()),
                        };
                        draft
                            .history
                            .record(|| (Texts::plain(before), start), edit, now);
                    }
                } else {
                    content.perform(action);
                }
            }
            EditorMessage::ChoosePicture => {
                output.changes.extend(self.commit(record, lookup));
                output.choose_picture = true;
            }
            EditorMessage::RemovePicture => {
                output.changes.extend(self.commit(record, lookup));
                output.changes.push(Change::Picture(None));
            }
        }
        output
    }

    /// Opens the search of a person in `field` and focuses it.
    fn open_person_search(
        &mut self,
        field: Field,
        record: &PersonRecord,
        lookup: Lookup<'_>,
        output: &mut EditorOutput,
    ) {
        self.switch_to(field, record, lookup, output);
        self.person_search = Some(field);
        output.focus = Some(field.id());
    }

    /// Starts typing in `field`, saving the field typed before.
    fn switch_to(
        &mut self,
        field: Field,
        record: &PersonRecord,
        lookup: Lookup<'_>,
        output: &mut EditorOutput,
    ) {
        if self.editing() == Some(field) {
            return;
        }
        output.changes.extend(self.commit(record, lookup));
        let saved = match field {
            Field::Date(target) => {
                let (mode, text, end) = date_input::texts(&event_date(record, target));
                Texts { text, end, mode }
            }
            _ if field.is_multiline() => Texts::plain(self.text_of(field)),
            _ => Texts::plain(shown_text(record, lookup, field)),
        };
        self.draft = Some(match self.rejected_of(field) {
            // A refused date comes back as it was typed, with its steps.
            Some(Rejected { draft, .. }) => Draft {
                saved,
                ..draft.clone()
            },
            None => Draft::new(field, saved),
        });
        self.highlighted = 0;
        self.pointer_on_suggestions = None;
    }

    /// Whether [`step_typing`](Self::step_typing) would find a step; `None`
    /// when the undo or redo is for the tree.
    pub fn can_step_typing(&self, redo: bool) -> Option<bool> {
        let history = &self.draft.as_ref()?.history;
        let step = if redo {
            history.can_redo()
        } else {
            history.can_undo()
        };
        (step || !self.is_unchanged()).then_some(step)
    }

    /// Undoes a step of the typing in the field being typed, or redoes a
    /// step undone with `redo`. Once the field shows its saved text again
    /// and has no step left, it holds no draft any more (except a field
    /// that closes when left, whose empty draft keeps it open): the undo or
    /// redo is for the tree, whose change the field then shows.
    pub fn step_typing(
        &mut self,
        redo: bool,
        record: &PersonRecord,
        lookup: Lookup<'_>,
    ) -> TypingStep {
        let Some(draft) = &self.draft else {
            return TypingStep::Tree;
        };
        let field = draft.field;
        let current = self.typed_state(draft);
        let Some(draft) = self.draft.as_mut() else {
            return TypingStep::Tree;
        };
        let state = if redo {
            draft.history.redo(current)
        } else {
            draft.history.undo(current)
        };
        let Some((texts, caret)) = state else {
            if !self.is_unchanged() {
                return TypingStep::Exhausted;
            }
            if !field.closes_when_left() {
                self.draft = None;
                // The field shows its saved date again.
                self.forget_rejected(field);
            }
            return TypingStep::Tree;
        };
        let place = match caret {
            Caret::Lines(cursor) => {
                let mut content = text_editor::Content::with_text(&texts.text);
                content.move_to(cursor);
                self.texts.insert(field, content);
                None
            }
            Caret::Line { end, index } => {
                draft.set_texts(texts);
                draft.caret = Some(caret);
                Some((if end { field.end_id() } else { field.id() }, index))
            }
        };
        self.highlighted = 0;
        // Like typing, a step undone or redone replaces a refused date.
        self.forget_rejected(field);
        // A list that disappears under the pointer reports no exit.
        if self
            .draft
            .as_ref()
            .is_none_or(|draft| suggestion_count(draft, record, lookup) == 0)
        {
            self.pointer_on_suggestions = None;
        }
        TypingStep::Done(place)
    }

    /// The state of the field of `draft`, with where its cursor is.
    fn typed_state(&self, draft: &Draft) -> (Texts, Caret) {
        if draft.field.is_multiline() {
            let content = self.texts.get(&draft.field).unwrap_or(&self.blank);
            (Texts::plain(content.text()), Caret::Lines(content.cursor()))
        } else {
            (draft.texts(), draft.line_caret())
        }
    }

    /// Whether the field being typed shows its saved texts again.
    fn is_unchanged(&self) -> bool {
        self.draft.as_ref().is_none_or(|draft| {
            if draft.field.is_multiline() {
                self.text_of(draft.field) == draft.saved.text
            } else {
                draft.texts() == draft.saved
            }
        })
    }

    /// The draft of `field`, when it is the field being typed.
    fn draft_of(&self, field: Field) -> Option<&Draft> {
        self.draft.as_ref().filter(|draft| draft.field == field)
    }

    /// What is typed in `field` and not saved: the field being typed, or a
    /// date that could not be saved.
    fn unsaved(&self, field: Field) -> Option<&Draft> {
        self.draft_of(field)
            .or_else(|| self.rejected_of(field).map(|rejected| &rejected.draft))
    }

    /// The date of `target` as it is typed, before it is saved: the saved one
    /// until another is written in full.
    pub fn typed_date(&self, record: &PersonRecord, target: EventRef) -> Date {
        self.unsaved(Field::Date(target))
            .and_then(|draft| date_input::build_typed(draft.mode, &draft.text, &draft.end))
            .unwrap_or_else(|| event_date(record, target))
    }

    /// Whether the person has a death, what is typed about it and not saved
    /// included.
    pub fn has_death(&self, record: &PersonRecord) -> bool {
        const FIELDS: [Field; 4] = [
            Field::Date(EventRef::Death),
            Field::Place(EventRef::Death),
            Field::Description(EventRef::Death),
            Field::Source(EventRef::Death),
        ];
        let saved = record.event(EventRef::Death);
        if FIELDS.iter().all(|field| self.unsaved(*field).is_none()) {
            // A death can be recorded without any detail.
            return saved.is_some();
        }
        let saved_something = |field| {
            saved.is_some_and(|death| match field {
                Field::Date(_) => !death.date.is_unknown(),
                Field::Place(_) => death.place.is_some(),
                Field::Description(_) => !death.description.is_empty(),
                Field::Source(_) => !death.source.is_empty(),
                _ => false,
            })
        };
        saved.is_some_and(|death| !death.associates.is_empty())
            || FIELDS.into_iter().any(|field| {
                self.typed_something(field)
                    .unwrap_or_else(|| saved_something(field))
            })
    }

    /// Whether what is typed in `field` and not saved is more than spaces;
    /// `None` when the field shows what is saved.
    fn typed_something(&self, field: Field) -> Option<bool> {
        let draft = self.unsaved(field)?;
        let filled = |text: &str| !text.trim().is_empty();
        Some(if field.is_multiline() {
            filled(&self.text_of(field))
        } else {
            filled(&draft.text) || (draft.mode.is_range() && filled(&draft.end))
        })
    }

    /// The date of `field` that could not be saved, if any.
    fn rejected_of(&self, field: Field) -> Option<&Rejected> {
        self.rejected
            .iter()
            .find(|rejected| rejected.draft.field == field)
    }

    /// Forgets the refused date of `field`, typed again or gone.
    fn forget_rejected(&mut self, field: Field) {
        self.rejected
            .retain(|rejected| rejected.draft.field != field);
    }

    /// Whether a date could not be saved: it is still in its field.
    pub fn has_rejected_dates(&self) -> bool {
        !self.rejected.is_empty()
    }

    /// Saves the field being typed: the change to apply, if any. An invalid
    /// date stays in its field with its error, and stays there when another
    /// field is typed.
    pub fn commit(&mut self, record: &PersonRecord, lookup: Lookup<'_>) -> Option<Change> {
        let draft = self.draft.take()?;
        let text = if draft.field.is_multiline() {
            self.text_of(draft.field)
        } else {
            draft.text.clone()
        };
        let change = match draft.field {
            Field::FirstNames => Change::FirstNames(text),
            Field::LastName => Change::LastName(text),
            Field::MarriedName => Change::MarriedName(text),
            Field::Nicknames => Change::Nicknames(text),
            Field::Professions => Change::Professions(text),
            Field::Title => Change::Title(text),
            Field::Notes => Change::Notes(text),
            Field::Description(target) => Change::Description(target, text),
            Field::Source(target) => Change::Source(target, text),
            Field::Date(target) => {
                self.forget_rejected(draft.field);
                match date_input::build(draft.mode, &draft.text, &draft.end) {
                    Ok(date) => Change::Date(target, date),
                    Err(error) => {
                        self.rejected.push(Rejected {
                            draft: draft.clone(),
                            error,
                        });
                        self.draft = Some(draft);
                        return None;
                    }
                }
            }
            Field::Place(target) => {
                let current = shown_text(record, lookup, draft.field);
                if text.trim() == current.trim() {
                    return None;
                }
                let list = suggestions(&lookup.places(), &text);
                let input = list
                    .get(self.highlighted)
                    .or_else(|| list.first())
                    .map_or(PlaceInput::None, Suggestion::input);
                Change::Place(target, input)
            }
            // A search left unfinished chooses nobody, and closes.
            Field::Person(_) | Field::Partner(_) | Field::Parent(_) => {
                if self.person_search == Some(draft.field) {
                    self.person_search = None;
                }
                return None;
            }
            Field::NewType(target) => {
                self.naming_type = None;
                if text.trim().is_empty() {
                    return None;
                }
                match target {
                    Some(id) => Change::Kind(id, KindInput::NewCustom(text)),
                    None => Change::AddEvent(KindInput::NewCustom(text)),
                }
            }
        };
        Some(change)
    }

    /// Saves the field being typed before the editor closes. The dates that
    /// could not be saved are dropped: their errors are returned, in the
    /// order they were refused, so that the user can be told.
    pub fn finish(
        &mut self,
        record: &PersonRecord,
        lookup: Lookup<'_>,
    ) -> (Option<Change>, Vec<DateInputError>) {
        let change = self.commit(record, lookup);
        self.draft = None;
        let errors = self
            .rejected
            .drain(..)
            .map(|rejected| rejected.error)
            .collect();
        (change, errors)
    }
}

/// The number of suggestions listed under the field being typed.
fn suggestion_count(draft: &Draft, record: &PersonRecord, lookup: Lookup<'_>) -> usize {
    match draft.field {
        Field::Place(_) => suggestions(&lookup.places(), &draft.text).len(),
        Field::Person(target) => lookup.person_entries(record, target, &draft.text),
        Field::Partner(id) => lookup.partner_entries(record, id, &draft.text),
        Field::Parent(_) => lookup.parents_for(record, &draft.text).len(),
        _ => 0,
    }
}

fn event_id(target: EventRef) -> Option<EventId> {
    match target {
        EventRef::Event(id) => Some(id),
        _ => None,
    }
}

fn event_date(record: &PersonRecord, target: EventRef) -> Date {
    record
        .event(target)
        .map_or(Date::Unknown, |event| event.date)
}

/// The fields of several lines shown for `record`: the notes, then the
/// description and source of the birth, the other events and the death,
/// recorded or not.
fn multiline_fields(record: &PersonRecord) -> Vec<Field> {
    let mut fields = vec![Field::Notes];
    for entry in record.life() {
        let target = match entry {
            LifeEntry::Birth => EventRef::Birth,
            LifeEntry::Death => EventRef::Death,
            LifeEntry::Event(event) => EventRef::Event(event.id),
        };
        fields.extend([Field::Description(target), Field::Source(target)]);
    }
    fields
}

/// The saved text of a field of several lines.
fn saved_text(record: &PersonRecord, field: Field) -> String {
    let event_text = |target: EventRef, text: fn(&Event) -> &str| {
        record
            .event(target)
            .map_or_else(String::new, |event| text(event).to_owned())
    };
    match field {
        Field::Notes => record.person.notes.clone(),
        Field::Description(target) => event_text(target, |event| &event.description),
        Field::Source(target) => event_text(target, |event| &event.source),
        _ => String::new(),
    }
}

/// The text a one-line field shows when it is not being typed.
fn shown_text(record: &PersonRecord, lookup: Lookup<'_>, field: Field) -> String {
    let person = &record.person;
    match field {
        Field::FirstNames => person.first_names.join(", "),
        Field::LastName => person.last_name.clone(),
        Field::MarriedName => person.married_name.clone().unwrap_or_default(),
        Field::Nicknames => person.nicknames.join(", "),
        Field::Professions => person.professions.join(", "),
        Field::Title => person.noble_title.clone().unwrap_or_default(),
        Field::Date(target) => date_input::texts(&event_date(record, target)).1,
        Field::Place(target) => record
            .event(target)
            .and_then(|event| event.place.as_ref())
            .map(|place| lookup.place_name(place))
            .unwrap_or_default(),
        Field::Notes | Field::Description(_) | Field::Source(_) => saved_text(record, field),
        // Typed from scratch.
        Field::NewType(_) | Field::Person(_) | Field::Partner(_) | Field::Parent(_) => {
            String::new()
        }
    }
}

/// What an edit of a field of several lines does, when nothing is selected.
fn lines_edit_kind(edit: &text_editor::Edit) -> EditKind {
    match edit {
        text_editor::Edit::Insert(_) => EditKind::Typing,
        text_editor::Edit::Enter => EditKind::NewLine,
        text_editor::Edit::Backspace | text_editor::Edit::Delete => EditKind::Deleting,
        text_editor::Edit::Paste(_) | text_editor::Edit::Indent | text_editor::Edit::Unindent => {
            EditKind::Replacing
        }
    }
}

/// `text` with its line endings written `\n`, whatever was pasted.
fn one_line_ending(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Localised text of a date input error.
pub fn date_error(l: &Localizer, error: DateInputError) -> String {
    l.text(match error {
        DateInputError::Format => msg::DATE_INPUT_FORMAT,
        DateInputError::Year => msg::DATE_INPUT_YEAR,
        DateInputError::Month => msg::DATE_INPUT_MONTH,
        DateInputError::Day => msg::DATE_INPUT_DAY,
        DateInputError::MissingBound => msg::DATE_INPUT_MISSING_BOUND,
        DateInputError::InvertedRange => msg::DATE_INPUT_INVERTED,
    })
}

/// The suggestions listed under `field`, which report the pointer so that a
/// press on one of them does not leave the field.
fn suggestion_list<'a>(
    field: Field,
    entries: Column<'a, EditorMessage>,
) -> Element<'a, EditorMessage> {
    mouse_area(container(entries).padding(2).style(theme::suggestions))
        .on_enter(EditorMessage::SuggestionsPointer(field, true))
        .on_exit(EditorMessage::SuggestionsPointer(field, false))
        .into()
}

/// An entry of a list, shown with a label.
#[derive(Debug, Clone, PartialEq)]
struct Choice<T> {
    value: T,
    label: String,
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// Draws the fields of a record.
#[derive(Debug, Clone)]
pub struct Fields<'a> {
    pub editor: &'a Editor,
    pub record: &'a PersonRecord,
    pub lookup: Lookup<'a>,
    pub l: &'a Localizer,
    /// Whether the married name field is shown.
    pub married_name: bool,
    /// Whether the tick "Is alive" is shown.
    pub alive: bool,
    /// The events flagged as one of several copies, each offered to be
    /// deleted or to take the others in.
    pub duplicated: Vec<EventId>,
}

pub fn label<'a, M: 'a>(content: String) -> Element<'a, M> {
    text(content).size(12).style(theme::muted).into()
}

pub fn heading<'a, M: 'a>(content: String) -> Element<'a, M> {
    text(content).size(13).font(BOLD).into()
}

impl<'a> Fields<'a> {
    fn draft_for(&self, field: Field) -> Option<&'a Draft> {
        self.editor
            .draft
            .as_ref()
            .filter(|draft| draft.field == field)
    }

    fn input(&self, field: Field, placeholder: String) -> Element<'a, EditorMessage> {
        let shown = self.draft_for(field).map_or_else(
            || shown_text(self.record, self.lookup, field),
            |draft| draft.text.clone(),
        );
        text_input(&placeholder, &shown)
            .id(field.id())
            .on_input(move |text| EditorMessage::Input(field, text))
            .on_submit(EditorMessage::Submit(field))
            .padding([4, 8])
            .size(14)
            .style(theme::field_input)
            .into()
    }

    /// A labelled text field.
    pub fn text_field(
        &self,
        title: String,
        field: Field,
        placeholder: String,
    ) -> Element<'a, EditorMessage> {
        column![label(title), self.input(field, placeholder)]
            .spacing(2)
            .into()
    }

    pub fn names(&self) -> Element<'a, EditorMessage> {
        let l = self.l;
        let person = &self.record.person;
        let sexes: Vec<Choice<Sex>> = Sex::ALL
            .into_iter()
            .map(|sex| Choice {
                value: sex,
                label: l.sex_long(sex),
            })
            .collect();
        let current = sexes
            .iter()
            .find(|choice| choice.value == person.sex)
            .cloned();
        let sex = select(sexes, current, |choice: Choice<Sex>| {
            EditorMessage::Sex(choice.value)
        })
        .padding([4, 8])
        .text_size(14)
        .width(Length::Fill);
        let sex = column![label(l.text(msg::PERSON_SEX)), sex].spacing(2);
        // The married name beside the sex, unless the settings hide it.
        let sex: Element<'a, EditorMessage> = if self.married_name {
            row![
                self.text_field(
                    l.text(msg::PERSON_MARRIED_NAME),
                    Field::MarriedName,
                    String::new(),
                ),
                sex,
            ]
            .spacing(8)
            .into()
        } else {
            sex.into()
        };
        let mut fields = column![
            self.text_field(
                l.text(msg::PERSON_LAST_NAME),
                Field::LastName,
                String::new(),
            ),
            sex,
            self.text_field(
                l.text(msg::PERSON_FIRST_NAMES),
                Field::FirstNames,
                l.text(msg::PERSON_FIRST_NAMES_PLACEHOLDER),
            ),
            self.text_field(
                l.text(msg::PERSON_NICKNAMES),
                Field::Nicknames,
                l.text(msg::PERSON_NICKNAMES_PLACEHOLDER),
            ),
            self.text_field(
                l.text(msg::FULL_CARD_PROFESSIONS),
                Field::Professions,
                l.text(msg::FULL_CARD_PROFESSIONS_PLACEHOLDER),
            ),
            check(
                l.text(msg::PERSON_NOBLE),
                person.is_noble(),
                EditorMessage::Noble
            )
            .size(16)
            .text_size(14)
            .spacing(8),
        ]
        .spacing(8);
        if person.noble_title.is_some() {
            fields = fields.push(self.text_field(
                l.text(msg::PERSON_TITLE),
                Field::Title,
                String::new(),
            ));
        }
        fields.into()
    }

    /// A date: its qualifier and one or two numeric fields.
    pub fn date(&self, target: EventRef) -> Element<'a, EditorMessage> {
        let l = self.l;
        let field = Field::Date(target);
        let draft = self.draft_for(field);
        let rejected = self.editor.rejected_of(field);
        let (mode, first, second) = match self.editor.unsaved(field) {
            Some(draft) => (draft.mode, draft.text.clone(), draft.end.clone()),
            None => date_input::texts(&event_date(self.record, target)),
        };
        let modes: Vec<Choice<DateMode>> = DateMode::ALL
            .into_iter()
            .map(|mode| Choice {
                value: mode,
                label: l.text(match mode {
                    DateMode::Exact => msg::DATE_MODE_EXACT,
                    DateMode::About => msg::DATE_MODE_ABOUT,
                    DateMode::Before => msg::DATE_MODE_BEFORE,
                    DateMode::After => msg::DATE_MODE_AFTER,
                    DateMode::Between => msg::DATE_MODE_BETWEEN,
                }),
            })
            .collect();
        let current = modes.iter().find(|choice| choice.value == mode).cloned();
        let qualifier = select(modes, current, move |choice: Choice<DateMode>| {
            EditorMessage::Mode(target, choice.value)
        })
        .padding([4, 8])
        .text_size(13)
        .width(Length::Fixed(96.0));
        let placeholder = l.text(msg::DATE_INPUT_PLACEHOLDER);
        let start = text_input(&placeholder, &first)
            .id(field.id())
            .on_input(move |text| EditorMessage::Input(field, text))
            .on_submit(EditorMessage::Submit(field))
            .padding([4, 8])
            .size(14)
            .style(theme::field_input);
        let mut inputs = row![qualifier, start].spacing(6).align_y(Alignment::Center);
        if mode.is_range() {
            let end = text_input(&placeholder, &second)
                .id(field.end_id())
                .on_input(move |text| EditorMessage::RangeEnd(target, text))
                .on_submit(EditorMessage::Submit(field))
                .padding([4, 8])
                .size(14)
                .style(theme::field_input);
            inputs = inputs
                .push(text(l.text(msg::DATE_MODE_AND)).size(13))
                .push(end);
        }
        let mut content = column![label(l.text(msg::EVENT_FIELD_DATE)), inputs].spacing(2);
        // The error of a date refused, else the warning of a date being
        // typed that cannot exist.
        if let Some(rejected) = rejected {
            content = content.push(
                text(date_error(l, rejected.error))
                    .size(12)
                    .style(theme::error_text),
            );
        } else if let Some(error) = draft.and_then(impossible_draft) {
            content = content.push(
                text(date_error(l, error))
                    .size(12)
                    .style(theme::warning_text),
            );
        }
        content.into()
    }

    /// A place, with suggestions while it is typed.
    pub fn place(&self, target: EventRef) -> Element<'a, EditorMessage> {
        let l = self.l;
        let field = Field::Place(target);
        let mut content = column![
            label(l.text(msg::EVENT_FIELD_PLACE)),
            self.input(field, l.text(msg::PLACE_PLACEHOLDER)),
        ]
        .spacing(2);
        if let Some(draft) = self.draft_for(field) {
            let list = suggestions(&self.lookup.places(), &draft.text);
            if !list.is_empty() {
                let entries = list.iter().enumerate().fold(
                    Column::new().spacing(1),
                    |entries, (index, suggestion)| {
                        let label = match suggestion {
                            Suggestion::Existing(_, name) => name.clone(),
                            Suggestion::New(name) => {
                                l.format(msg::PLACE_NEW, &[("name", name.clone().into())])
                            }
                            Suggestion::FreeText(text) => {
                                l.format(msg::PLACE_FREE_TEXT, &[("name", text.clone().into())])
                            }
                        };
                        entries.push(
                            button(text(label).size(13))
                                .width(Length::Fill)
                                .padding([3, 8])
                                .style(theme::list_entry(index == self.editor.highlighted))
                                .on_press(EditorMessage::Suggestion(target, suggestion.input())),
                        )
                    },
                );
                content = content.push(suggestion_list(field, entries));
            }
        }
        content.into()
    }

    /// The description and source of an event, each as high as its text.
    pub fn details(&self, target: EventRef) -> Element<'a, EditorMessage> {
        let l = self.l;
        let area = |title, field, placeholder| {
            column![
                label(l.text(title)),
                self.multiline(field, placeholder, [4, 8], Length::Shrink),
            ]
            .spacing(2)
        };
        column![
            area(
                msg::EVENT_FIELD_DESCRIPTION,
                Field::Description(target),
                String::new(),
            ),
            area(
                msg::EVENT_FIELD_SOURCE,
                Field::Source(target),
                l.text(msg::EVENT_SOURCE_PLACEHOLDER),
            ),
        ]
        .spacing(8)
        .into()
    }

    /// The text editor of a field of several lines; with
    /// [`Length::Shrink`], it grows with its text.
    fn multiline(
        &self,
        field: Field,
        placeholder: String,
        padding: [u16; 2],
        height: Length,
    ) -> Element<'a, EditorMessage> {
        let content = self.editor.texts.get(&field).unwrap_or(&self.editor.blank);
        text_editor(content)
            .id(field.id())
            .on_action(move |action| EditorMessage::Text(field, action))
            .placeholder(placeholder)
            .padding(padding)
            .size(14)
            .height(height)
            .style(theme::field_editor)
            .into()
    }

    /// The birth or death of the person: date, place, description, source.
    /// The tick "Is alive" is beside the title of the death.
    pub fn unique_event(&self, target: EventRef) -> Element<'a, EditorMessage> {
        let kind = match target {
            EventRef::Death => EventKind::Death,
            _ => EventKind::Birth,
        };
        let mut title = row![heading(self.l.event_kind(kind, None)), space::horizontal()]
            .align_y(Alignment::Center);
        if kind == EventKind::Death && self.alive {
            title = title.push(
                check(
                    self.l.text(msg::PERSON_ALIVE),
                    self.record.person.alive,
                    EditorMessage::Alive,
                )
                .size(16)
                .text_size(14)
                .spacing(8),
            );
        }
        column![
            title,
            self.date(target),
            self.place(target),
            self.persons(target),
            self.details(target),
        ]
        .spacing(6)
        .into()
    }

    fn type_choices(&self, keep: Option<EventKind>) -> Vec<Choice<TypeChoice>> {
        let l = self.l;
        let owner = self.record.person.id;
        let taken = |kind: EventKind| {
            kind.is_unique_per_person()
                && Some(kind) != keep
                && self
                    .record
                    .events
                    .iter()
                    .any(|event| event.kind == kind && event.participants.is_only(owner))
        };
        let mut choices: Vec<Choice<TypeChoice>> = [
            EventKind::Birth,
            EventKind::Baptism,
            EventKind::Marriage,
            EventKind::Death,
        ]
        .into_iter()
        .filter(|kind| !taken(*kind))
        .map(|kind| Choice {
            value: TypeChoice::Kind(kind),
            label: l.event_kind(kind, None),
        })
        .collect();
        choices.extend(
            self.lookup
                .event_types()
                .into_iter()
                .map(|event_type| Choice {
                    value: TypeChoice::Kind(EventKind::Custom(event_type.id)),
                    label: event_type.name.clone(),
                }),
        );
        choices.push(Choice {
            value: TypeChoice::Other,
            label: l.text(msg::EVENT_TYPE_OTHER),
        });
        choices
    }

    fn new_type_input(&self, target: Option<EventId>) -> Option<Element<'a, EditorMessage>> {
        if self.editor.naming_type != Some(target) {
            return None;
        }
        let field = Field::NewType(target);
        Some(self.input(field, self.l.text(msg::EVENT_TYPE_NAME_PLACEHOLDER)))
    }

    /// An event of the list, with all its fields.
    pub fn event(&self, event: &'a Event) -> Element<'a, EditorMessage> {
        let l = self.l;
        let target = EventRef::Event(event.id);
        let choices = self.type_choices(Some(event.kind));
        let current = choices
            .iter()
            .find(|choice| choice.value == TypeChoice::Kind(event.kind))
            .cloned();
        let id = event.id;
        let kind = select(choices, current, move |choice: Choice<TypeChoice>| {
            EditorMessage::Type(Some(id), choice.value)
        })
        .padding([4, 8])
        .text_size(14)
        .width(Length::Fill);
        let remove = tooltip(
            button(icons::bin())
                .padding(6)
                .style(theme::link)
                .on_press(EditorMessage::RemoveEvent(target)),
            container(text(l.text(msg::EVENT_REMOVE)).size(13))
                .padding(6)
                .style(theme::panel),
            tooltip::Position::Top,
        );
        let mut content =
            column![row![kind, remove].spacing(6).align_y(Alignment::Center)].spacing(6);
        if self.duplicated.contains(&id) {
            content = content.push(self.duplicate_warning(event));
        }
        if let Some(input) = self.new_type_input(Some(id)) {
            content = content.push(input);
        }
        content = content.push(self.date(target)).push(self.place(target));
        if event.kind.has_partner() {
            content = content.push(self.partner(event)).push(self.ceremony(event));
        }
        if let Some(linked) = self.linked(event) {
            content = content.push(linked);
        }
        content
            .push(self.persons(target))
            .push(self.details(target))
            .into()
    }

    /// The warning of a copy of an event, with the buttons deleting it or
    /// merging the other copies into it.
    fn duplicate_warning(&self, event: &Event) -> Element<'a, EditorMessage> {
        let l = self.l;
        let copies = copies_of(self.lookup.tree, event.id);
        let action = |label: MessageId, help: MessageId, message: EditorMessage| {
            tooltip(
                button(text(l.text(label)).size(12))
                    .padding([2, 8])
                    .style(theme::secondary)
                    .on_press(message),
                container(text(l.text(help)).size(13))
                    .padding(6)
                    .style(theme::panel),
                tooltip::Position::Top,
            )
        };
        container(
            row![
                text(l.format(msg::EVENT_DUPLICATE, &[("count", copies.into())]))
                    .size(13)
                    .style(theme::warning_text)
                    .width(Length::Fill),
                action(
                    msg::EVENT_DUPLICATE_DELETE,
                    msg::EVENT_DUPLICATE_DELETE_HELP,
                    EditorMessage::RemoveEvent(EventRef::Event(event.id)),
                ),
                action(
                    msg::EVENT_DUPLICATE_MERGE,
                    msg::EVENT_DUPLICATE_MERGE_HELP,
                    EditorMessage::MergeDuplicates(event.id),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(8)
        .width(Length::Fill)
        .style(theme::attention_box)
        .into()
    }

    fn name(&self, person: PersonId) -> String {
        self.lookup.tree.person(person).map_or_else(
            || self.l.text(msg::UNKNOWN),
            |person| self.l.person_name(person),
        )
    }

    /// A person of an event: their name (a link to them, except in a form),
    /// then the buttons acting on them.
    fn person_row(
        &self,
        person: PersonId,
        actions: Vec<Element<'a, EditorMessage>>,
    ) -> Element<'a, EditorMessage> {
        let shown: Element<'a, EditorMessage> = if self.lookup.draft.is_none() {
            button(text(self.name(person)).size(14))
                .padding([1, 4])
                .style(theme::link)
                .on_press(EditorMessage::ShowPerson(person))
                .into()
        } else {
            // Leaving the form would lose the new person.
            container(text(self.name(person)).size(14))
                .padding([1, 4])
                .into()
        };
        actions
            .into_iter()
            .fold(row![shown, space::horizontal()], Row::push)
            .spacing(2)
            .align_y(Alignment::Center)
            .into()
    }

    /// A button of a person row sending `message`, with the tooltip
    /// `label`.
    fn row_button(
        &self,
        content: impl Into<Element<'a, EditorMessage>>,
        padding: [u16; 2],
        message: EditorMessage,
        label: MessageId,
    ) -> Element<'a, EditorMessage> {
        tooltip(
            button(content)
                .padding(padding)
                .style(theme::link)
                .on_press(message),
            container(text(self.l.text(label)).size(13))
                .padding(6)
                .style(theme::panel),
            tooltip::Position::Top,
        )
        .into()
    }

    /// The "×" button of a person row.
    fn remove_button(
        &self,
        message: EditorMessage,
        label: MessageId,
    ) -> Element<'a, EditorMessage> {
        self.row_button(text("×").size(14), [0, 6], message, label)
    }

    /// The persons a baptism or a custom event is shared with, besides the
    /// person of the card: their names, each with a button making them one
    /// of its other persons again and a "×" taking them out of the event.
    /// Nothing for the other kinds, or when it is shared with nobody.
    fn linked(&self, event: &Event) -> Option<Element<'a, EditorMessage>> {
        if !event.kind.can_be_linked() {
            return None;
        }
        let id = event.id;
        let mut linked = event.participants.others(self.record.person.id).peekable();
        linked.peek()?;
        let rows = linked.fold(
            column![label(self.l.text(msg::EVENT_FIELD_LINKED))].spacing(2),
            |rows, person| {
                rows.push(self.person_row(
                    person,
                    vec![
                        self.row_button(
                            icons::unlink(),
                            [2, 4],
                            EditorMessage::Unlink(id, person),
                            msg::EVENT_UNLINK_PERSON,
                        ),
                        self.remove_button(
                            EditorMessage::RemoveLinked(id, person),
                            msg::EVENT_REMOVE_PERSON,
                        ),
                    ],
                ))
            },
        );
        Some(rows.into())
    }

    /// The partner of a marriage: their name with a button removing them;
    /// without one, a link opening the search that chooses them, or the
    /// search itself: the known partners, then the matches of the typed
    /// name, then "New person…" (except in a form).
    fn partner(&self, event: &Event) -> Element<'a, EditorMessage> {
        let l = self.l;
        let id = event.id;
        let mut content = column![label(l.text(msg::EVENT_FIELD_PARTNER))].spacing(2);
        if let Some(partner) = event.participants.others(self.record.person.id).next() {
            let remove =
                self.remove_button(EditorMessage::Partner(id, None), msg::EVENT_REMOVE_PARTNER);
            return content.push(self.person_row(partner, vec![remove])).into();
        }
        let field = Field::Partner(id);
        if self.editor.person_search != Some(field) {
            return content
                .push(
                    button(text(l.text(msg::EVENT_CHOOSE_PARTNER)).size(13))
                        .padding([2, 4])
                        .style(theme::link)
                        .on_press(EditorMessage::OpenPartnerSearch(id)),
                )
                .into();
        }
        content = content.push(self.input(field, l.text(msg::EVENT_PERSON_SEARCH_PLACEHOLDER)));
        let query = self
            .draft_for(field)
            .map_or("", |draft| draft.text.as_str());
        let found = self.lookup.partners_for(self.record, id, query);
        let highlighted = self.editor.highlighted;
        let mut entries =
            found
                .iter()
                .enumerate()
                .fold(Column::new().spacing(1), |entries, (index, person)| {
                    entries.push(
                        button(text(self.name(*person)).size(13))
                            .width(Length::Fill)
                            .padding([3, 8])
                            .style(theme::list_entry(index == highlighted))
                            .on_press(EditorMessage::Partner(id, Some(*person))),
                    )
                });
        if self.lookup.offers_new_person() {
            entries = entries.push(
                button(text(l.text(msg::EVENT_NEW_PERSON)).size(13))
                    .width(Length::Fill)
                    .padding([3, 8])
                    .style(theme::list_entry(highlighted >= found.len()))
                    .on_press(EditorMessage::NewPartner(id)),
            );
        }
        if !found.is_empty() || self.lookup.offers_new_person() {
            content = content.push(suggestion_list(field, entries));
        }
        content.into()
    }

    /// The parents of the person, each a link with a button opening the
    /// search of the person replacing them and a "×" removing them, for the
    /// person only. Nothing when no parent is known.
    pub fn parents(&self, parents: &[PersonId]) -> Option<Element<'a, EditorMessage>> {
        if parents.is_empty() {
            return None;
        }
        let l = self.l;
        let mut content = column![heading(l.text(msg::FULL_CARD_PARENTS))].spacing(4);
        for &parent in parents {
            let replace = self.row_button(
                text(l.text(msg::FULL_CARD_REPLACE)).size(13),
                [1, 4],
                EditorMessage::OpenParentSearch(parent),
                msg::FULL_CARD_REPLACE_PARENT,
            );
            let remove = self.remove_button(
                EditorMessage::RemoveParent(parent),
                msg::FULL_CARD_REMOVE_PARENT,
            );
            content = content.push(self.person_row(parent, vec![replace, remove]));
            if self.editor.person_search == Some(Field::Parent(parent)) {
                content = content.push(self.parent_search(parent));
            }
        }
        Some(content.into())
    }

    /// The search of the person replacing `parent`, with its matches.
    fn parent_search(&self, parent: PersonId) -> Element<'a, EditorMessage> {
        let field = Field::Parent(parent);
        let mut content =
            column![self.input(field, self.l.text(msg::EVENT_PERSON_SEARCH_PLACEHOLDER))]
                .spacing(2);
        let query = self
            .draft_for(field)
            .map_or("", |draft| draft.text.as_str());
        let found = self.lookup.parents_for(self.record, query);
        if !found.is_empty() {
            let highlighted = self.editor.highlighted;
            let entries = found.iter().enumerate().fold(
                Column::new().spacing(1),
                |entries, (index, person)| {
                    entries.push(
                        button(text(self.name(*person)).size(13))
                            .width(Length::Fill)
                            .padding([3, 8])
                            .style(theme::list_entry(index == highlighted))
                            .on_press(EditorMessage::ReplaceParent {
                                old: parent,
                                new: *person,
                            }),
                    )
                },
            );
            content = content.push(suggestion_list(field, entries));
        }
        content.into()
    }

    /// Whether a marriage was civil or religious.
    fn ceremony(&self, event: &Event) -> Element<'a, EditorMessage> {
        let l = self.l;
        let choices: Vec<Choice<Option<Ceremony>>> = std::iter::once(None)
            .chain(Ceremony::ALL.map(Some))
            .map(|ceremony| Choice {
                value: ceremony,
                label: l.ceremony(ceremony),
            })
            .collect();
        let current = choices
            .iter()
            .find(|choice| choice.value == event.ceremony)
            .cloned();
        let id = event.id;
        let list = select(choices, current, move |choice: Choice<Option<Ceremony>>| {
            EditorMessage::Ceremony(id, choice.value)
        })
        .padding([4, 8])
        .text_size(14)
        .width(Length::Fill);
        column![label(l.text(msg::EVENT_FIELD_CEREMONY)), list]
            .spacing(2)
            .into()
    }

    /// The other persons of an event: their names (links to them, except in
    /// a form), each removable and, for a baptism or a custom event, with a
    /// button sharing the event with them; then a link opening the search
    /// that adds one, or the search itself.
    fn persons(&self, target: EventRef) -> Element<'a, EditorMessage> {
        let l = self.l;
        let event = self.record.event(target);
        let associates = event.map_or(&[][..], |event| event.associates.as_slice());
        let linkable = event
            .filter(|event| event.kind.can_be_linked())
            .map(|event| event.id);
        let mut content = Column::new().spacing(2);
        if !associates.is_empty() {
            content = content.push(label(l.text(msg::EVENT_FIELD_PERSONS)));
        }
        for &person in associates {
            let mut actions = Vec::with_capacity(2);
            if let Some(id) = linkable {
                actions.push(self.row_button(
                    icons::link(),
                    [2, 4],
                    EditorMessage::Link(id, person),
                    msg::EVENT_LINK_PERSON,
                ));
            }
            actions.push(self.remove_button(
                EditorMessage::RemoveAssociate(target, person),
                msg::EVENT_REMOVE_PERSON,
            ));
            content = content.push(self.person_row(person, actions));
        }
        if self.editor.person_search != Some(Field::Person(target)) {
            return content
                .push(
                    button(text(l.text(msg::EVENT_ADD_PERSON)).size(13))
                        .padding([2, 4])
                        .style(theme::link)
                        .on_press(EditorMessage::OpenPersonSearch(target)),
                )
                .into();
        }
        let field = Field::Person(target);
        content = content.push(self.input(field, l.text(msg::EVENT_PERSON_SEARCH_PLACEHOLDER)));
        let found = self.draft_for(field).map_or_else(Vec::new, |draft| {
            self.lookup.persons_for(self.record, target, &draft.text)
        });
        let highlighted = self.editor.highlighted;
        let mut entries =
            found
                .iter()
                .enumerate()
                .fold(Column::new().spacing(1), |entries, (index, person)| {
                    entries.push(
                        button(text(self.name(*person)).size(13))
                            .width(Length::Fill)
                            .padding([3, 8])
                            .style(theme::list_entry(index == highlighted))
                            .on_press(EditorMessage::AddAssociate(target, *person)),
                    )
                });
        if self.lookup.offers_new_person() {
            entries = entries.push(
                button(text(l.text(msg::EVENT_NEW_PERSON)).size(13))
                    .width(Length::Fill)
                    .padding([3, 8])
                    .style(theme::list_entry(highlighted >= found.len()))
                    .on_press(EditorMessage::NewAssociate(target)),
            );
        }
        if !found.is_empty() || self.lookup.offers_new_person() {
            content = content.push(suggestion_list(field, entries));
        }
        content.into()
    }

    /// The birth, the other events and the death in the order of
    /// [`PersonRecord::life`], each a section of its own between rules,
    /// then the list adding an event.
    pub fn life(&self) -> Element<'a, EditorMessage> {
        let l = self.l;
        let record: &'a PersonRecord = self.record;
        let mut items: Vec<Element<'a, EditorMessage>> = Vec::new();
        for entry in record.life() {
            if !items.is_empty() {
                items.push(rule::horizontal(1).style(theme::separator).into());
            }
            items.push(match entry {
                LifeEntry::Birth => self.unique_event(EventRef::Birth),
                LifeEntry::Death => self.unique_event(EventRef::Death),
                LifeEntry::Event(event) => self.event(event),
            });
        }
        let add = select(
            self.type_choices(None),
            None::<Choice<TypeChoice>>,
            |choice: Choice<TypeChoice>| EditorMessage::Type(None, choice.value),
        )
        .placeholder(l.text(msg::EVENT_ADD))
        // Its entries add events: the arrows must not add one by accident.
        .arrows(false)
        .padding([4, 8])
        .text_size(14)
        .width(Length::Fill);
        items.push(add.into());
        if let Some(input) = self.new_type_input(None) {
            items.push(input);
        }
        Column::with_children(items).spacing(14).into()
    }

    pub fn notes(&self) -> Element<'a, EditorMessage> {
        let editor = self.multiline(
            Field::Notes,
            self.l.text(msg::FULL_CARD_NOTES_PLACEHOLDER),
            [8, 8],
            Length::Fixed(NOTES_HEIGHT),
        );
        column![heading(self.l.text(msg::FULL_CARD_NOTES)), editor]
            .spacing(6)
            .into()
    }

    /// The picture actions under a picture.
    pub fn picture_actions(&self) -> Element<'a, EditorMessage> {
        let l = self.l;
        let mut actions = row![
            button(text(l.text(msg::PICTURE_CHOOSE)).size(12))
                .padding([2, 4])
                .style(theme::link)
                .on_press(EditorMessage::ChoosePicture)
        ]
        .spacing(2);
        if self.record.person.picture.is_some() {
            actions = actions.push(
                button(text(l.text(msg::PICTURE_REMOVE)).size(12))
                    .padding([2, 4])
                    .style(theme::link)
                    .on_press(EditorMessage::RemovePicture),
            );
        }
        actions.push(space::horizontal()).into()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use geneiced_core::{Person, PersonId};

    use super::*;

    fn place(raw: i64, name: &str) -> Place {
        Place {
            id: PlaceId::from_raw(raw),
            name: name.to_owned(),
        }
    }

    #[test]
    fn exact_places_come_first_then_a_new_place() {
        let lyon = place(1, "Lyon");
        let villeurbanne = place(2, "Lyon-Villeurbanne");
        let saint = place(3, "Saint-Genis-les-Ollières près de Lyon");
        let places = [&saint, &villeurbanne, &lyon];
        assert_eq!(
            suggestions(&places, " lyon "),
            [
                Suggestion::Existing(lyon.id, "Lyon".into()),
                Suggestion::Existing(villeurbanne.id, "Lyon-Villeurbanne".into()),
                Suggestion::Existing(saint.id, saint.name.clone()),
                Suggestion::FreeText("lyon".into()),
            ]
        );
        assert_eq!(
            suggestions(&places, "Ly"),
            [
                Suggestion::New("Ly".into()),
                Suggestion::Existing(lyon.id, "Lyon".into()),
                Suggestion::Existing(villeurbanne.id, "Lyon-Villeurbanne".into()),
                Suggestion::Existing(saint.id, saint.name.clone()),
                Suggestion::FreeText("Ly".into()),
            ]
        );
        assert!(suggestions(&places, "  ").is_empty());
    }

    fn record() -> PersonRecord {
        PersonRecord {
            person: Person {
                last_name: "Valbrume".into(),
                ..Person::new(PersonId::from_raw(1))
            },
            events: Vec::new(),
        }
    }

    #[test]
    fn typing_in_another_field_saves_the_previous_one() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let output = editor.update(
            EditorMessage::Input(Field::LastName, "Corbel".into()),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        assert_eq!(editor.editing(), Some(Field::LastName));
        let output = editor.update(
            EditorMessage::Input(Field::Professions, "Baker".into()),
            &record,
            lookup,
        );
        assert_eq!(output.changes, [Change::LastName("Corbel".into())]);
        let output = editor.update(EditorMessage::Submit(Field::Professions), &record, lookup);
        assert_eq!(output.changes, [Change::Professions("Baker".into())]);
        assert_eq!(editor.editing(), None);
    }

    #[test]
    fn first_names_are_shown_separated_by_commas() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let mut record = record();
        record.person.first_names = vec!["Jean".into(), "Marie Anne".into()];
        assert_eq!(
            shown_text(&record, lookup, Field::FirstNames),
            "Jean, Marie Anne"
        );
        let mut editor = Editor::new(&record);
        editor.update(
            EditorMessage::Input(Field::FirstNames, "Jean, Marie Anne, Odile".into()),
            &record,
            lookup,
        );
        let output = editor.update(EditorMessage::Submit(Field::FirstNames), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::FirstNames("Jean, Marie Anne, Odile".into())]
        );
    }

    #[test]
    fn invalid_dates_stay_in_their_field() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let field = Field::Date(EventRef::Birth);
        editor.update(
            EditorMessage::Input(field, "31/02/1850".into()),
            &record,
            lookup,
        );
        let output = editor.update(EditorMessage::Submit(field), &record, lookup);
        assert!(output.changes.is_empty());
        assert_eq!(editor.editing(), Some(field));
        assert_eq!(
            editor.rejected_of(field).map(|rejected| rejected.error),
            Some(DateInputError::Day)
        );

        // Choosing "between" waits for the end of the range.
        editor.update(EditorMessage::Input(field, "1850".into()), &record, lookup);
        let output = editor.update(
            EditorMessage::Mode(EventRef::Birth, DateMode::Between),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        assert_eq!(output.focus, Some(field.end_id()));
        let output = editor.update(
            EditorMessage::RangeEnd(EventRef::Birth, "1852".into()),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        let output = editor.update(EditorMessage::Submit(field), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::Date(
                EventRef::Birth,
                "BET 1850 AND 1852".parse().unwrap()
            )]
        );

        editor.update(EditorMessage::Input(field, "1850/".into()), &record, lookup);
        let (change, errors) = editor.finish(&record, lookup);
        assert_eq!((change, errors), (None, vec![DateInputError::Format]));
        assert_eq!(editor.editing(), None);
        assert!(!editor.has_rejected_dates());
    }

    #[test]
    fn a_qualifier_chosen_before_the_date_waits_for_it() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let birth = Field::Date(EventRef::Birth);
        let output = editor.update(
            EditorMessage::Mode(EventRef::Birth, DateMode::About),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        assert_eq!(output.focus, Some(birth.id()));
        assert_eq!(
            editor.draft_of(birth).map(|draft| draft.mode),
            Some(DateMode::About)
        );
        editor.update(EditorMessage::Input(birth, "1850".into()), &record, lookup);
        let output = editor.update(EditorMessage::Submit(birth), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::Date(EventRef::Birth, "ABT 1850".parse().unwrap())]
        );

        // A range starts with its first date, then waits for its second.
        let death = Field::Date(EventRef::Death);
        let output = editor.update(
            EditorMessage::Mode(EventRef::Death, DateMode::Between),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        assert_eq!(output.focus, Some(death.id()));
        editor.update(EditorMessage::Input(death, "1900".into()), &record, lookup);
        let output = editor.update(
            EditorMessage::RangeEnd(EventRef::Death, "1910".into()),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        let output = editor.update(EditorMessage::Submit(death), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::Date(
                EventRef::Death,
                "BET 1900 AND 1910".parse().unwrap()
            )]
        );

        // Left without a date, nothing is recorded.
        editor.update(
            EditorMessage::Mode(EventRef::Birth, DateMode::Before),
            &record,
            lookup,
        );
        let (change, errors) = editor.finish(&record, lookup);
        assert_eq!(change, Some(Change::Date(EventRef::Birth, Date::Unknown)));
        assert!(errors.is_empty());
    }

    #[test]
    fn a_refused_date_stays_when_another_field_is_typed() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let (birth, death) = (Field::Date(EventRef::Birth), Field::Date(EventRef::Death));
        let refused = |editor: &Editor, field| {
            editor.rejected_of(field).map(|rejected| {
                (
                    rejected.draft.mode,
                    rejected.draft.text.clone(),
                    rejected.error,
                )
            })
        };
        editor.update(
            EditorMessage::Input(birth, "36/18/1998".into()),
            &record,
            lookup,
        );
        assert!(!editor.has_rejected_dates(), "not refused while typed");

        // Typing in another field refuses the date, which stays.
        let output = editor.update(
            EditorMessage::Input(Field::LastName, "Corbel".into()),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        assert_eq!(editor.editing(), Some(Field::LastName));
        assert_eq!(
            refused(&editor, birth),
            Some((DateMode::Exact, "36/18/1998".into(), DateInputError::Month))
        );
        let output = editor.update(EditorMessage::Submit(Field::LastName), &record, lookup);
        assert_eq!(output.changes, [Change::LastName("Corbel".into())]);
        assert!(editor.has_rejected_dates());

        // A second refused date.
        editor.update(
            EditorMessage::Input(death, "31/04/1990".into()),
            &record,
            lookup,
        );
        editor.update(EditorMessage::Submit(death), &record, lookup);
        assert_eq!(editor.rejected.len(), 2);

        // Back to the first one: it goes on from what was typed.
        let output = editor.update(
            EditorMessage::Mode(EventRef::Birth, DateMode::About),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        assert_eq!(
            refused(&editor, birth),
            Some((DateMode::About, "36/18/1998".into(), DateInputError::Month))
        );
        editor.update(
            EditorMessage::Input(birth, "16/08/1998".into()),
            &record,
            lookup,
        );
        assert!(editor.rejected_of(birth).is_none(), "typed again");
        let output = editor.update(EditorMessage::Submit(birth), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::Date(
                EventRef::Birth,
                "ABT 1998-08-16".parse().unwrap()
            )]
        );

        // The editor closes: the date still refused is reported.
        let (change, errors) = editor.finish(&record, lookup);
        assert_eq!((change, errors), (None, vec![DateInputError::Day]));
        assert!(!editor.has_rejected_dates());
    }

    #[test]
    fn a_refused_date_goes_with_its_event() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let mut record = record();
        let event = Event::new(
            EventId::from_raw(7),
            EventKind::Baptism,
            geneiced_core::Participants::single(record.person.id),
        );
        record.events.push(event.clone());
        let target = EventRef::Event(event.id);
        let mut editor = Editor::new(&record);
        editor.update(
            EditorMessage::Input(Field::Date(target), "30/02/1850".into()),
            &record,
            lookup,
        );
        editor.update(EditorMessage::Submit(Field::Date(target)), &record, lookup);
        editor.update(
            EditorMessage::Input(Field::Professions, "Baker".into()),
            &record,
            lookup,
        );
        assert!(editor.has_rejected_dates());
        // Removed elsewhere (undo...), then with the bin.
        record.events.clear();
        editor.refresh(&record);
        assert!(!editor.has_rejected_dates());

        record.events.push(event);
        editor.update(
            EditorMessage::Input(Field::Date(target), "30/02/1850".into()),
            &record,
            lookup,
        );
        editor.update(EditorMessage::Submit(Field::Date(target)), &record, lookup);
        editor.update(
            EditorMessage::Input(Field::Professions, "Baker".into()),
            &record,
            lookup,
        );
        let output = editor.update(EditorMessage::RemoveEvent(target), &record, lookup);
        assert_eq!(
            output.changes,
            [
                Change::Professions("Baker".into()),
                Change::RemoveEvent(target)
            ]
        );
        assert!(!editor.has_rejected_dates());
    }

    #[test]
    fn impossible_dates_are_told_while_typed() {
        let draft = |mode, text: &str, end: &str| {
            let texts = Texts {
                text: text.into(),
                end: end.into(),
                mode,
            };
            Draft::new(Field::Date(EventRef::Birth), texts)
        };
        let warned = |mode, text, end| impossible_draft(&draft(mode, text, end));
        assert_eq!(
            warned(DateMode::Exact, "36/18/1998", ""),
            Some(DateInputError::Month)
        );
        assert_eq!(
            warned(DateMode::Before, "29/02/1900", ""),
            Some(DateInputError::Day)
        );
        // Still being typed, or another format: told when saved.
        assert_eq!(warned(DateMode::Exact, "36/18/199", ""), None);
        assert_eq!(warned(DateMode::Exact, "1850/", ""), None);
        // The end of a range counts for ranges only.
        assert_eq!(
            warned(DateMode::Between, "1850", "31/04/1860"),
            Some(DateInputError::Day)
        );
        assert_eq!(warned(DateMode::Exact, "1850", "31/04/1860"), None);
        assert_eq!(warned(DateMode::Between, "1850", "1860"), None);
    }

    #[test]
    fn a_typed_place_becomes_a_record_unless_unchanged() {
        let mut tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let lyon = place(tree.new_place_id().raw(), "Lyon");
        tree.apply(&geneiced_core::Operation::InsertPlace(lyon.clone()))
            .unwrap();
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let field = Field::Place(EventRef::Birth);
        editor.update(EditorMessage::Input(field, "lyon".into()), &record, lookup);
        let output = editor.update(EditorMessage::Submit(field), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::Place(
                EventRef::Birth,
                PlaceInput::Existing(lyon.id)
            )]
        );
        editor.update(EditorMessage::Input(field, "Brest".into()), &record, lookup);
        assert!(editor.move_highlight(true, &record, lookup));
        let output = editor.update(EditorMessage::Submit(field), &record, lookup);
        assert_eq!(
            output.changes,
            [Change::Place(
                EventRef::Birth,
                PlaceInput::FreeText("Brest".into())
            )]
        );
        // Leaving an untouched place saves nothing.
        editor.update(EditorMessage::Input(field, String::new()), &record, lookup);
        assert_eq!(editor.commit(&record, lookup), None);
    }

    fn edit(field: Field, edit: text_editor::Edit) -> EditorMessage {
        EditorMessage::Text(field, text_editor::Action::Edit(edit))
    }

    #[test]
    fn descriptions_and_sources_hold_several_lines() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let description = Field::Description(EventRef::Birth);
        for action in [
            text_editor::Edit::Insert('a'),
            text_editor::Edit::Enter,
            text_editor::Edit::Paste(std::sync::Arc::new("b\r\nc".into())),
        ] {
            let output = editor.update(edit(description, action), &record, lookup);
            assert!(output.changes.is_empty());
        }
        assert_eq!(editor.editing(), Some(description));
        // Moving the cursor of another field saves nothing; typing in it
        // saves the text typed before, its pasted line ending included.
        let source = Field::Source(EventRef::Death);
        let output = editor.update(
            EditorMessage::Text(source, text_editor::Action::Move(text_editor::Motion::Home)),
            &record,
            lookup,
        );
        assert!(output.changes.is_empty());
        let output = editor.update(
            edit(source, text_editor::Edit::Insert('S')),
            &record,
            lookup,
        );
        assert_eq!(
            output.changes,
            [Change::Description(EventRef::Birth, "a\nb\nc".into())]
        );
        assert_eq!(
            editor.commit(&record, lookup),
            Some(Change::Source(EventRef::Death, "S".into()))
        );
    }

    #[test]
    fn texts_of_several_lines_follow_the_record_except_the_one_typed() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let mut record = record();
        record.person.notes = "Notes".into();
        let mut editor = Editor::new(&record);
        assert_eq!(editor.text_of(Field::Notes), "Notes");
        assert_eq!(editor.text_of(Field::Source(EventRef::Birth)), "");

        // An event added elsewhere (undo, redo...) gets its texts.
        let id = EventId::from_raw(7);
        let mut event = Event::new(
            id,
            EventKind::Baptism,
            geneiced_core::Participants::single(record.person.id),
        );
        event.description = "Line one\nLine two".into();
        record.events.push(event);
        let typed = Field::Source(EventRef::Event(id));
        editor.update(edit(typed, text_editor::Edit::Insert('x')), &record, lookup);
        record.events[0].source = "Saved elsewhere".into();
        record.person.notes = "Changed".into();
        editor.refresh(&record);
        let description = Field::Description(EventRef::Event(id));
        assert_eq!(editor.text_of(description), "Line one\nLine two");
        assert_eq!(editor.text_of(Field::Notes), "Changed");
        assert_eq!(editor.text_of(typed), "x", "the text being typed stays");

        // The texts of an event that is gone are forgotten.
        editor.commit(&record, lookup);
        record.events.clear();
        editor.refresh(&record);
        assert!(!editor.texts.contains_key(&description));
        assert!(!editor.texts.contains_key(&typed));
        assert_eq!(editor.texts.len(), multiline_fields(&record).len());
    }

    /// The time `ms` milliseconds after `t0`.
    fn after(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn typing_is_undone_by_steps_then_left_to_the_tree() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let field = Field::LastName;
        let t0 = Instant::now();
        // Typed after the saved "Valbrume", with a pause before "rb".
        for (text, ms) in [
            ("Valbrume ", 0),
            ("Valbrume C", 100),
            ("Valbrume Co", 200),
            ("Valbrume Cor", 1500),
            ("Valbrume Corb", 1600),
        ] {
            let message = EditorMessage::Input(field, text.into());
            let output = editor.update_at(message, &record, lookup, after(t0, ms));
            assert!(output.changes.is_empty());
        }
        let step = |editor: &mut Editor, redo| editor.step_typing(redo, &record, lookup);
        let shown = |editor: &Editor| editor.draft_of(field).map(|draft| draft.text.clone());

        assert_eq!(
            step(&mut editor, false),
            TypingStep::Done(Some((field.id(), 11)))
        );
        assert_eq!(shown(&editor).as_deref(), Some("Valbrume Co"));
        assert_eq!(
            step(&mut editor, true),
            TypingStep::Done(Some((field.id(), 13)))
        );
        assert_eq!(shown(&editor).as_deref(), Some("Valbrume Corb"));
        // Nothing left to redo, and the text typed is still to be saved.
        assert_eq!(step(&mut editor, true), TypingStep::Exhausted);
        assert_eq!(
            step(&mut editor, false),
            TypingStep::Done(Some((field.id(), 11)))
        );
        assert_eq!(
            step(&mut editor, false),
            TypingStep::Done(Some((field.id(), 8)))
        );
        assert_eq!(shown(&editor).as_deref(), Some("Valbrume"));
        assert_eq!(editor.editing(), Some(field));
        // Back to the saved text: the next undo is for the tree, and the
        // field has nothing to save.
        assert_eq!(step(&mut editor, false), TypingStep::Tree);
        assert_eq!(editor.editing(), None);
        assert_eq!(editor.commit(&record, lookup), None);
        assert_eq!(step(&mut editor, true), TypingStep::Tree);

        // A field saved after an undo saves what is left.
        let message = EditorMessage::Input(field, "Valbrume-".into());
        editor.update_at(message, &record, lookup, after(t0, 5000));
        let message = EditorMessage::Input(field, "Valbrume-Corbel".into());
        editor.update_at(message, &record, lookup, after(t0, 5100));
        assert_eq!(
            step(&mut editor, false),
            TypingStep::Done(Some((field.id(), 9)))
        );
        assert_eq!(
            editor.commit(&record, lookup),
            Some(Change::LastName("Valbrume-".into()))
        );
    }

    #[test]
    fn a_date_is_undone_with_its_qualifier_and_both_inputs() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let field = Field::Date(EventRef::Birth);
        let t0 = Instant::now();
        let message = EditorMessage::Input(field, "1850".into());
        editor.update_at(message, &record, lookup, t0);
        let message = EditorMessage::Mode(EventRef::Birth, DateMode::Between);
        let output = editor.update_at(message, &record, lookup, after(t0, 10));
        assert_eq!(output.focus, Some(field.end_id()));
        let message = EditorMessage::RangeEnd(EventRef::Birth, "1852".into());
        editor.update_at(message, &record, lookup, after(t0, 20));

        let mut step = || editor.step_typing(false, &record, lookup);
        assert_eq!(step(), TypingStep::Done(Some((field.end_id(), 0))));
        assert_eq!(step(), TypingStep::Done(Some((field.id(), 4))));
        let draft = editor.draft_of(field).unwrap();
        assert_eq!(
            (draft.text.as_str(), draft.end.as_str(), draft.mode),
            ("1850", "", DateMode::Exact)
        );
        let mut step = || editor.step_typing(false, &record, lookup);
        assert_eq!(step(), TypingStep::Done(Some((field.id(), 0))));
        assert_eq!(step(), TypingStep::Tree);
        assert_eq!(editor.editing(), None);
    }

    #[test]
    fn several_lines_are_undone_by_line_and_cursor() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let field = Field::Description(EventRef::Birth);
        let t0 = Instant::now();
        for (action, ms) in [
            (text_editor::Edit::Insert('a'), 0),
            (text_editor::Edit::Insert('b'), 100),
            (text_editor::Edit::Enter, 200),
            (text_editor::Edit::Insert('c'), 300),
        ] {
            editor.update_at(edit(field, action), &record, lookup, after(t0, ms));
        }
        assert_eq!(editor.text_of(field), "ab\nc");
        let cursor = |editor: &Editor| {
            let position = editor.texts[&field].cursor().position;
            (position.line, position.column)
        };

        let mut step = |redo| editor.step_typing(redo, &record, lookup);
        assert_eq!(step(false), TypingStep::Done(None));
        assert_eq!(editor.text_of(field), "ab");
        assert_eq!(cursor(&editor), (0, 2));
        let mut step = |redo| editor.step_typing(redo, &record, lookup);
        assert_eq!(step(true), TypingStep::Done(None));
        assert_eq!(editor.text_of(field), "ab\nc");
        assert_eq!(cursor(&editor), (1, 1));
        let mut step = |redo| editor.step_typing(redo, &record, lookup);
        assert_eq!(step(false), TypingStep::Done(None));
        assert_eq!(step(false), TypingStep::Done(None));
        assert_eq!(editor.text_of(field), "");
        let mut step = |redo| editor.step_typing(redo, &record, lookup);
        assert_eq!(step(false), TypingStep::Tree);
        assert_eq!(editor.editing(), None);

        // Typing over a selection is a step of its own.
        editor.update_at(
            edit(field, text_editor::Edit::Insert('x')),
            &record,
            lookup,
            t0,
        );
        let select = text_editor::Action::SelectAll;
        editor.update_at(EditorMessage::Text(field, select), &record, lookup, t0);
        let typed_over = text_editor::Edit::Insert('y');
        editor.update_at(edit(field, typed_over), &record, lookup, after(t0, 10));
        assert_eq!(editor.text_of(field), "y");
        assert_eq!(
            editor.step_typing(false, &record, lookup),
            TypingStep::Done(None)
        );
        assert_eq!(editor.text_of(field), "x");
    }

    #[test]
    fn undone_searches_and_type_names_stay_open_until_left() {
        let tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let names = NameIndex::new(&tree);
        let lookup = Lookup {
            tree: &tree,
            draft: None,
            names: &names,
        };
        let record = record();
        let mut editor = Editor::new(&record);
        let field = Field::Person(EventRef::Birth);
        let t0 = Instant::now();
        let message = EditorMessage::OpenPersonSearch(EventRef::Birth);
        editor.update_at(message, &record, lookup, t0);
        let message = EditorMessage::Input(field, "Od".into());
        editor.update_at(message, &record, lookup, after(t0, 10));
        let mut step = || editor.step_typing(false, &record, lookup);
        assert_eq!(step(), TypingStep::Done(Some((field.id(), 0))));
        assert_eq!(step(), TypingStep::Tree);
        // Its empty query is its draft: leaving it closes it.
        assert_eq!(editor.editing(), Some(field));
        assert_eq!(editor.person_search, Some(field));
        assert_eq!(editor.commit(&record, lookup), None);
        assert_eq!(editor.person_search, None);

        // So does the name of a new event type.
        let field = Field::NewType(None);
        let message = EditorMessage::Type(None, TypeChoice::Other);
        editor.update_at(message, &record, lookup, after(t0, 20));
        let message = EditorMessage::Input(field, "Census".into());
        editor.update_at(message, &record, lookup, after(t0, 30));
        let mut step = || editor.step_typing(false, &record, lookup);
        assert_eq!(step(), TypingStep::Done(Some((field.id(), 0))));
        assert_eq!(step(), TypingStep::Tree);
        assert_eq!(editor.editing(), Some(field));
        assert_eq!(editor.naming_type, Some(None));
        assert_eq!(editor.commit(&record, lookup), None);
        assert_eq!(editor.naming_type, None);
    }
}
