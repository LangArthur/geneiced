//! The statistics page: figures about the whole tree, as tiles at the top,
//! then one card per group with tables, distributions getting a bar in each
//! row.
//!
//! The figures are computed when the page is shown after the tree changed
//! (see [`StatisticsView::refresh`]); their texts are formatted when drawn,
//! so that a language change needs nothing else. The list of incomplete
//! cards is folded at first, then listed by pages, so that a large tree
//! stays quick to draw.

use geneiced_core::import_warning::{ListedWarning, listed};
use geneiced_core::statistics::{AgeFigures, Average, GenerationRow, Missing, Statistics};
use geneiced_core::{
    CompletenessChecks, Document, EventKind, FamilyTree, ImportWarningId, PersonId, WarningChecks,
};
use geneiced_i18n::{Localizer, MessageId, msg};
use iced::alignment::Horizontal;
use iced::widget::{Column, button, column, container, row, scrollable, space, text, tooltip};
use iced::{Alignment, Element, Length};

use crate::selectable::selectable;
use crate::theme;
use crate::tree_page::labels::BOLD;

const PAGE_MAX_WIDTH: f32 = 1100.0;
const TILE_WIDTH: f32 = 172.0;
/// Room for a label on two lines, so that all tiles have the same height.
const TILE_HEIGHT: f32 = 92.0;
const BAR_WIDTH: f32 = 140.0;
const SMALL_BAR_WIDTH: f32 = 80.0;
const BAR_HEIGHT: f32 = 8.0;
const RANKING_WIDTH: f32 = 340.0;
const COUNT_WIDTH: f32 = 80.0;
const PERCENT_WIDTH: f32 = 64.0;
/// Incomplete cards listed at first, and added by "Show more".
pub const INCOMPLETE_PAGE: usize = 50;

/// An age measure of the life figures: its label, and where to read it.
type Measure = (MessageId, fn(&AgeFigures) -> &Average);

#[derive(Debug, Clone)]
pub enum Message {
    /// A name in the longest lives or the incomplete cards: the application
    /// shows the person on the family tree page.
    ShowPerson(PersonId),
    /// Lists more incomplete cards.
    ShowMoreIncomplete,
    /// Unfolds or folds the list of incomplete cards.
    ToggleIncomplete,
    /// Lists more import warnings.
    ShowMoreImportWarnings,
    /// Unfolds or folds the list of import warnings.
    ToggleImportWarnings,
    /// The "×" of an import warning: the application dismisses it like the
    /// Dismiss button of the full card (undoable).
    DismissImportWarning(ImportWarningId),
}

#[derive(Debug)]
pub struct StatisticsView {
    statistics: Option<Statistics>,
    /// Revision of the document, warning and completeness checks and day the
    /// figures were computed from.
    built_from: Option<(u64, WarningChecks, CompletenessChecks)>,
    /// Whether the list of incomplete cards is unfolded.
    incomplete_open: bool,
    /// Number of incomplete cards listed once it is.
    incomplete_shown: usize,
    /// Every import warning, closest to the root person first.
    import_warnings: Vec<ListedWarning>,
    import_warnings_open: bool,
    import_warnings_shown: usize,
}

impl Default for StatisticsView {
    fn default() -> Self {
        Self {
            statistics: None,
            built_from: None,
            incomplete_open: false,
            incomplete_shown: INCOMPLETE_PAGE,
            import_warnings: Vec::new(),
            import_warnings_open: false,
            import_warnings_shown: INCOMPLETE_PAGE,
        }
    }
}

impl StatisticsView {
    /// Computes the figures again if the tree or the warning or completeness
    /// checks changed since.
    pub fn refresh(
        &mut self,
        document: &Document,
        warnings: WarningChecks,
        completeness: CompletenessChecks,
    ) {
        let source = (document.revision(), warnings, completeness);
        if self.built_from != Some(source) {
            self.statistics = Some(Statistics::of(document.tree(), warnings, completeness));
            self.import_warnings = listed(document.tree());
            self.built_from = Some(source);
        }
    }

    /// Handles the messages of the page; [`Message::ShowPerson`] and
    /// [`Message::DismissImportWarning`] are the application's.
    pub fn update(&mut self, message: Message) {
        match message {
            Message::ShowMoreIncomplete => self.incomplete_shown += INCOMPLETE_PAGE,
            Message::ToggleIncomplete => self.incomplete_open = !self.incomplete_open,
            Message::ShowMoreImportWarnings => self.import_warnings_shown += INCOMPLETE_PAGE,
            Message::ToggleImportWarnings => {
                self.import_warnings_open = !self.import_warnings_open;
            }
            Message::ShowPerson(_) | Message::DismissImportWarning(_) => {}
        }
    }

    #[cfg(test)]
    pub fn statistics(&self) -> Option<&Statistics> {
        self.statistics.as_ref()
    }
}

pub fn view<'a>(
    page: &'a StatisticsView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let Some(statistics) = &page.statistics else {
        return container(text(l.text(msg::NAV_STATISTICS)).size(28))
            .padding(32)
            .into();
    };
    let mut content = column![
        text(l.text(msg::NAV_STATISTICS)).size(28),
        tiles(statistics, l),
        overview(statistics, tree, l),
        quality(statistics, l),
        incomplete(statistics, l),
        incomplete_list(page, statistics, tree, l),
    ]
    .spacing(28)
    .max_width(PAGE_MAX_WIDTH);
    if !page.import_warnings.is_empty() {
        content = content.push(import_warnings_list(page, tree, l));
    }
    let content = content
        .push(generations(statistics, l))
        .push(life(statistics, tree, l))
        .push(rankings(statistics, l));
    scrollable(container(content).padding(32).width(Length::Fill))
        .style(theme::scrolling)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn tiles<'a>(statistics: &Statistics, l: &Localizer) -> Element<'a, Message> {
    let persons = statistics.overview.persons;
    let tile = |value: String, label: String| {
        container(
            column![
                text(value).size(26).font(BOLD),
                text(label).size(13).style(theme::muted),
            ]
            .spacing(2),
        )
        .padding([12, 16])
        .width(Length::Fixed(TILE_WIDTH))
        .height(Length::Fixed(TILE_HEIGHT))
        .style(theme::section_card)
    };
    let counted = |value: usize, id: MessageId| {
        tile(
            l.integer(value as u128),
            l.format(id, &[("count", value.into())]),
        )
    };
    let deepest = statistics.generations.deepest;
    let lifespan = statistics
        .life
        .everyone
        .lifespan
        .mean()
        .map_or_else(|| l.text(msg::STATS_NO_VALUE), |mean| years(l, mean));
    row![
        counted(persons, msg::STATS_TILE_PERSONS),
        tile(
            l.integer(u128::from(deepest)),
            l.format(
                msg::STATS_TILE_GENERATIONS,
                &[("count", i64::from(deepest).into())]
            ),
        ),
        counted(statistics.overview.events, msg::STATS_TILE_EVENTS),
        counted(statistics.overview.places, msg::STATS_TILE_PLACES),
        tile(lifespan, l.text(msg::STATS_TILE_LIFESPAN)),
        counted(
            persons.saturating_sub(statistics.incomplete.cards.len()),
            msg::STATS_TILE_COMPLETE,
        ),
        tile(
            l.percent(share(statistics.quality.with_birth_date, persons)),
            l.text(msg::STATS_TILE_BIRTH_DATES),
        ),
        counted(statistics.overview.outside, msg::STATS_TILE_OUTSIDE),
    ]
    .spacing(12)
    .wrap()
    .vertical_spacing(12)
    .into()
}

fn overview<'a>(statistics: &Statistics, tree: &FamilyTree, l: &Localizer) -> Element<'a, Message> {
    let overview = &statistics.overview;
    let persons = overview.persons;
    let by_sex = card(
        None,
        column![
            share_row(l, l.text(msg::STATS_MEN), overview.men, persons),
            share_row(l, l.text(msg::STATS_WOMEN), overview.women, persons),
            share_row(
                l,
                l.text(msg::STATS_UNKNOWN_SEX),
                overview.unknown_sex,
                persons
            ),
        ]
        .spacing(6)
        .into(),
    );
    let events =
        overview
            .events_by_kind
            .iter()
            .fold(Column::new().spacing(6), |list, (kind, count)| {
                list.push(share_row(
                    l,
                    event_kind_name(tree, *kind, l),
                    *count,
                    overview.events,
                ))
            });
    let events = card(Some(l.text(msg::STATS_EVENTS_BY_TYPE)), events.into());
    let date = |date: Option<geneiced_core::Date>| {
        date.map_or_else(|| l.text(msg::STATS_NO_VALUE), |date| l.date(&date))
    };
    let details = card(
        None,
        column![
            value_row(
                l.text(msg::STATS_PLACES),
                l.integer(overview.places as u128)
            ),
            value_row(
                l.text(msg::STATS_CUSTOM_TYPES),
                l.integer(overview.custom_types as u128),
            ),
            value_row(l.text(msg::STATS_EARLIEST_DATE), date(overview.earliest)),
            value_row(l.text(msg::STATS_LATEST_DATE), date(overview.latest)),
        ]
        .spacing(6)
        .into(),
    );
    section(
        l.text(msg::STATS_OVERVIEW),
        None,
        column![by_sex, events, details].spacing(12).into(),
    )
}

fn quality<'a>(statistics: &Statistics, l: &Localizer) -> Element<'a, Message> {
    let quality = &statistics.quality;
    let persons = statistics.overview.persons;
    let rows = [
        (msg::STATS_WITH_BIRTH_DATE, quality.with_birth_date),
        (msg::STATS_WITH_DEATH_DATE, quality.with_death_date),
        (msg::STATS_ALIVE, quality.alive),
        (msg::STATS_WITH_PLACE, quality.with_place),
        (msg::STATS_WITH_SOURCE, quality.with_source),
        (msg::STATS_WITH_WARNINGS, quality.with_warnings),
        (
            msg::STATS_SUSPECTED_DUPLICATES,
            quality.suspected_duplicates,
        ),
    ]
    .into_iter()
    .fold(Column::new().spacing(6), |list, (id, count)| {
        list.push(share_row(l, l.text(id), count, persons))
    });
    section(l.text(msg::STATS_QUALITY), None, card(None, rows.into()))
}

/// How many cards miss something, in all and by item.
fn incomplete<'a>(statistics: &Statistics, l: &Localizer) -> Element<'a, Message> {
    let persons = statistics.overview.persons;
    let incomplete = &statistics.incomplete;
    let rows = incomplete.by_missing.iter().fold(
        Column::new().spacing(6).push(share_row(
            l,
            l.text(msg::STATS_INCOMPLETE_TOTAL),
            incomplete.cards.len(),
            persons,
        )),
        |list, (item, count)| {
            list.push(share_row(
                l,
                l.text(missing_count(*item, incomplete.checks)),
                *count,
                persons,
            ))
        },
    );
    let help = if incomplete.checks.exact_dates {
        msg::STATS_INCOMPLETE_HELP_STRICT
    } else {
        msg::STATS_INCOMPLETE_HELP
    };
    section(
        l.text(msg::STATS_INCOMPLETE),
        Some(l.text(help)),
        card(None, rows.into()),
    )
}

/// The incomplete cards, closest to the root person first, each saying what
/// it misses; the names show the person in the family tree. The list is
/// folded until it is asked for.
fn incomplete_list<'a>(
    page: &StatisticsView,
    statistics: &Statistics,
    tree: &FamilyTree,
    l: &Localizer,
) -> Element<'a, Message> {
    let cards = &statistics.incomplete.cards;
    let checks = statistics.incomplete.checks;
    let title = l.text(msg::STATS_INCOMPLETE_LIST);
    if cards.is_empty() {
        return section(
            title,
            None,
            card(
                None,
                text(l.text(msg::STATS_INCOMPLETE_NONE))
                    .style(theme::muted)
                    .into(),
            ),
        );
    }
    let total = cards.len();
    let toggle = |label: MessageId| {
        button(text(l.text(label)).size(13))
            .padding([4, 10])
            .style(theme::secondary)
            .on_press(Message::ToggleIncomplete)
    };
    let count = text(l.format(
        msg::STATS_INCOMPLETE_COUNT,
        &[
            ("count", total.into()),
            ("value", l.integer(total as u128).into()),
        ],
    ));
    if !page.incomplete_open {
        return section(
            title,
            Some(l.text(msg::STATS_INCOMPLETE_LIST_HELP)),
            card(
                None,
                row![
                    count,
                    space::horizontal(),
                    toggle(msg::STATS_INCOMPLETE_SHOW)
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
            ),
        );
    }
    let shown = page.incomplete_shown.min(total);
    let mut list = cards[..shown]
        .iter()
        .fold(Column::new().spacing(8), |list, entry| {
            let Some(person) = tree.person(entry.person) else {
                return list;
            };
            let date = |kind| {
                tree.unique_event(entry.person, kind).map_or_else(
                    || l.text(msg::STATS_NO_VALUE),
                    |event| l.short_date(&event.date),
                )
            };
            let dates = l.format(
                msg::STATS_DATES,
                &[
                    ("birth", date(EventKind::Birth).into()),
                    ("death", date(EventKind::Death).into()),
                ],
            );
            let items = entry
                .missing
                .iter()
                .map(|item| l.text(missing_item(*item, checks)))
                .collect::<Vec<_>>()
                .join(", ");
            list.push(
                row![
                    column![
                        button(text(l.person_name(person)).size(14))
                            .padding([2, 4])
                            .style(theme::link)
                            .on_press(Message::ShowPerson(entry.person)),
                        selectable(dates).size(12).style(theme::muted),
                    ]
                    .width(Length::FillPortion(2)),
                    selectable(l.format(msg::STATS_MISSING, &[("items", items.into())]))
                        .size(13)
                        .width(Length::FillPortion(3)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
        });
    let mut footer = row![
        text(l.format(
            msg::STATS_INCOMPLETE_SHOWN,
            &[
                ("shown", l.integer(shown as u128).into()),
                ("total", l.integer(total as u128).into()),
            ],
        ))
        .size(13)
        .style(theme::muted)
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if shown < total {
        let more = INCOMPLETE_PAGE.min(total - shown);
        footer = footer.push(
            button(
                text(l.format(
                    msg::STATS_INCOMPLETE_MORE,
                    &[
                        ("count", more.into()),
                        ("value", l.integer(more as u128).into()),
                    ],
                ))
                .size(13),
            )
            .padding([4, 10])
            .style(theme::secondary)
            .on_press(Message::ShowMoreIncomplete),
        );
    }
    footer = footer
        .push(space::horizontal())
        .push(toggle(msg::STATS_INCOMPLETE_HIDE));
    list = column![
        row![count, space::horizontal()].align_y(Alignment::Center),
        list,
        footer,
    ]
    .spacing(12);
    section(
        title,
        Some(l.text(msg::STATS_INCOMPLETE_LIST_HELP)),
        card(None, list.into()),
    )
}

/// The import warnings of the tree, closest to the root person first: the
/// names show the person, and the "×" at the end of a warning dismisses it.
/// The list is folded until it is asked for, then listed by pages.
fn import_warnings_list<'a>(
    page: &StatisticsView,
    tree: &FamilyTree,
    l: &Localizer,
) -> Element<'a, Message> {
    let warnings = &page.import_warnings;
    let total = warnings.len();
    let toggle = |label: MessageId| {
        button(text(l.text(label)).size(13))
            .padding([4, 10])
            .style(theme::secondary)
            .on_press(Message::ToggleImportWarnings)
    };
    let count = text(l.format(
        msg::STATS_IMPORT_WARNINGS_COUNT,
        &[
            ("count", total.into()),
            ("value", l.integer(total as u128).into()),
        ],
    ));
    let title = l.text(msg::STATS_IMPORT_WARNINGS);
    let help = Some(l.text(msg::STATS_IMPORT_WARNINGS_HELP));
    if !page.import_warnings_open {
        let folded = row![
            count,
            space::horizontal(),
            toggle(msg::STATS_INCOMPLETE_SHOW)
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        return section(title, help, card(None, folded.into()));
    }
    let shown = page.import_warnings_shown.min(total);
    let list = warnings[..shown]
        .iter()
        .fold(Column::new().spacing(8), |list, entry| {
            let (Some(person), Some(warning)) = (
                tree.person(entry.person),
                tree.import_warning(entry.warning),
            ) else {
                return list;
            };
            list.push(
                row![
                    button(text(l.person_name(person)).size(14))
                        .padding([2, 4])
                        .style(theme::link)
                        .on_press(Message::ShowPerson(entry.person))
                        .width(Length::FillPortion(2)),
                    selectable(l.import_warning(tree, warning))
                        .size(13)
                        .width(Length::FillPortion(3)),
                    tooltip(
                        button(text("×").size(14))
                            .padding([0, 6])
                            .style(theme::link)
                            .on_press(Message::DismissImportWarning(entry.warning)),
                        container(text(l.text(msg::STATS_IMPORT_WARNING_DISMISS)).size(13))
                            .padding(6)
                            .style(theme::panel),
                        tooltip::Position::Top,
                    ),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
        });
    let mut footer = row![
        text(l.format(
            msg::STATS_INCOMPLETE_SHOWN,
            &[
                ("shown", l.integer(shown as u128).into()),
                ("total", l.integer(total as u128).into()),
            ],
        ))
        .size(13)
        .style(theme::muted)
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if shown < total {
        let more = INCOMPLETE_PAGE.min(total - shown);
        footer = footer.push(
            button(
                text(l.format(
                    msg::STATS_INCOMPLETE_MORE,
                    &[
                        ("count", more.into()),
                        ("value", l.integer(more as u128).into()),
                    ],
                ))
                .size(13),
            )
            .padding([4, 10])
            .style(theme::secondary)
            .on_press(Message::ShowMoreImportWarnings),
        );
    }
    footer = footer
        .push(space::horizontal())
        .push(toggle(msg::STATS_INCOMPLETE_HIDE));
    let body = column![
        row![count, space::horizontal()].align_y(Alignment::Center),
        list,
        footer,
    ]
    .spacing(12);
    section(title, help, card(None, body.into()))
}

/// The label counting the cards missing `item`, as judged by `checks`.
fn missing_count(item: Missing, checks: CompletenessChecks) -> MessageId {
    match (item, checks.exact_dates) {
        (Missing::FirstNames, _) => msg::STATS_MISSING_FIRST_NAMES,
        (Missing::LastName, _) => msg::STATS_MISSING_LAST_NAME,
        (Missing::Sex, _) => msg::STATS_MISSING_SEX,
        (Missing::BirthDate, false) => msg::STATS_MISSING_BIRTH_DATE,
        (Missing::BirthDate, true) => msg::STATS_MISSING_BIRTH_DATE_EXACT,
        (Missing::DeathDate, false) => msg::STATS_MISSING_DEATH_DATE,
        (Missing::DeathDate, true) => msg::STATS_MISSING_DEATH_DATE_EXACT,
        (Missing::MarriageDate, false) => msg::STATS_MISSING_MARRIAGE_DATE,
        (Missing::MarriageDate, true) => msg::STATS_MISSING_MARRIAGE_DATE_EXACT,
    }
}

/// The name of `item` in the list of what a card misses, as judged by
/// `checks`.
fn missing_item(item: Missing, checks: CompletenessChecks) -> MessageId {
    match (item, checks.exact_dates) {
        (Missing::FirstNames, _) => msg::STATS_ITEM_FIRST_NAMES,
        (Missing::LastName, _) => msg::STATS_ITEM_LAST_NAME,
        (Missing::Sex, _) => msg::STATS_ITEM_SEX,
        (Missing::BirthDate, false) => msg::STATS_ITEM_BIRTH_DATE,
        (Missing::BirthDate, true) => msg::STATS_ITEM_BIRTH_DATE_EXACT,
        (Missing::DeathDate, false) => msg::STATS_ITEM_DEATH_DATE,
        (Missing::DeathDate, true) => msg::STATS_ITEM_DEATH_DATE_EXACT,
        (Missing::MarriageDate, false) => msg::STATS_ITEM_MARRIAGE_DATE,
        (Missing::MarriageDate, true) => msg::STATS_ITEM_MARRIAGE_DATE_EXACT,
    }
}

fn generations<'a>(statistics: &Statistics, l: &Localizer) -> Element<'a, Message> {
    let generations = &statistics.generations;
    if generations.rows.is_empty() {
        return section(
            l.text(msg::STATS_GENERATIONS),
            None,
            card(
                None,
                text(l.text(msg::STATS_NO_ANCESTORS))
                    .style(theme::muted)
                    .into(),
            ),
        );
    }
    let header = row![
        header_cell(l.text(msg::STATS_GENERATION), Length::Fixed(100.0)),
        header_cell(l.text(msg::STATS_KNOWN), Length::FillPortion(3)),
        header_cell(
            l.text(msg::STATS_COMPLETENESS),
            Length::Fixed(BAR_WIDTH + PERCENT_WIDTH + 8.0)
        ),
        header_cell(l.text(msg::STATS_DISTINCT), Length::FillPortion(2)),
        header_cell(l.text(msg::STATS_COLLAPSE), Length::Fixed(130.0)),
    ]
    .spacing(12);
    let table = generations.rows.iter().fold(
        Column::new().spacing(6).push(header),
        |table, generation| table.push(generation_row(l, generation)),
    );
    let mut summary = column![text(l.format(
        msg::STATS_DISTINCT_ANCESTORS,
        &[
            ("count", generations.distinct_ancestors.into()),
            (
                "ancestors",
                l.integer(generations.distinct_ancestors as u128).into()
            ),
        ],
    ))]
    .spacing(4);
    summary = summary.push(text(l.format(
        msg::STATS_GENERATIONS_COLLAPSE,
        &[("value", l.percent(generations.collapse()).into())],
    )));
    let listed = u32::try_from(generations.rows.len()).unwrap_or(u32::MAX);
    if generations.deepest > listed {
        summary = summary.push(
            text(l.format(
                msg::STATS_GENERATIONS_MORE,
                &[("count", i64::from(generations.deepest - listed).into())],
            ))
            .style(theme::muted),
        );
    }
    section(
        l.text(msg::STATS_GENERATIONS),
        Some(l.text(msg::STATS_GENERATIONS_HELP)),
        card(None, column![table, summary].spacing(14).into()),
    )
}

fn generation_row<'a>(l: &Localizer, generation: &GenerationRow) -> Element<'a, Message> {
    let ratio = l.format(
        msg::STATS_RATIO,
        &[
            ("known", l.integer(generation.known).into()),
            (
                "possible",
                l.digits(&generation.possible().to_string()).into(),
            ),
        ],
    );
    row![
        text(l.integer(u128::from(generation.generation))).width(Length::Fixed(100.0)),
        text(ratio).width(Length::FillPortion(3)),
        row![
            bar(generation.completeness(), BAR_WIDTH),
            text(l.percent(generation.completeness()))
                .width(Length::Fixed(PERCENT_WIDTH))
                .align_x(Horizontal::Right),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fixed(BAR_WIDTH + PERCENT_WIDTH + 8.0)),
        text(l.integer(generation.distinct as u128)).width(Length::FillPortion(2)),
        text(l.percent(generation.collapse())).width(Length::Fixed(130.0)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn life<'a>(statistics: &Statistics, tree: &FamilyTree, l: &Localizer) -> Element<'a, Message> {
    let life = &statistics.life;
    let title = l.text(msg::STATS_LIFE);
    let help = Some(l.text(msg::STATS_LIFE_HELP));
    if life.everyone.is_empty() {
        return section(
            title,
            help,
            card(
                None,
                text(l.text(msg::STATS_NO_LIFE_FIGURES))
                    .style(theme::muted)
                    .into(),
            ),
        );
    }
    let measures: [Measure; 3] = [
        (msg::STATS_LIFESPAN, |ages| &ages.lifespan),
        (msg::STATS_FIRST_CHILD, |ages| &ages.first_child),
        (msg::STATS_FIRST_MARRIAGE, |ages| &ages.first_marriage),
    ];

    // By sex: a row per measure, a column per group.
    let groups = [
        (msg::STATS_MEN, &life.men),
        (msg::STATS_WOMEN, &life.women),
        (msg::STATS_EVERYONE, &life.everyone),
    ];
    let header = groups.iter().fold(
        row![space().width(Length::FillPortion(2))].spacing(12),
        |header, (id, _)| header.push(header_cell(l.text(*id), Length::FillPortion(2))),
    );
    let by_sex = measures.iter().fold(
        Column::new().spacing(8).push(header),
        |table, (id, measure)| {
            let cells = groups.iter().fold(
                row![text(l.text(*id)).width(Length::FillPortion(2))].spacing(12),
                |cells, (_, ages)| cells.push(average_cell(l, measure(ages))),
            );
            table.push(cells.align_y(Alignment::Center))
        },
    );

    // By century of birth: a row per century, a column per measure.
    let header = measures.iter().fold(
        row![header_cell(
            l.text(msg::STATS_BY_CENTURY),
            Length::FillPortion(2)
        )]
        .spacing(12),
        |header, (id, _)| header.push(header_cell(l.text(*id), Length::FillPortion(2))),
    );
    let by_century = life.by_century.iter().fold(
        Column::new().spacing(8).push(header),
        |table, (century, ages)| {
            let label = l.format(
                msg::STATS_CENTURY,
                &[
                    ("start", century.to_string().into()),
                    ("end", (century + 99).to_string().into()),
                ],
            );
            let cells = measures.iter().fold(
                row![text(label).width(Length::FillPortion(2))].spacing(12),
                |cells, (_, measure)| cells.push(average_cell(l, measure(ages))),
            );
            table.push(cells.align_y(Alignment::Center))
        },
    );

    let mut content = column![card(None, by_sex.into()), card(None, by_century.into())].spacing(12);
    if !life.longest_lives.is_empty() {
        let lives =
            life.longest_lives
                .iter()
                .fold(Column::new().spacing(2), |list, (person, age)| {
                    match tree.person(*person) {
                        Some(record) => {
                            let date = |kind| {
                                tree.unique_event(*person, kind).map_or_else(
                                    || l.text(msg::STATS_NO_VALUE),
                                    |event| l.short_date(&event.date),
                                )
                            };
                            let dates = l.format(
                                msg::STATS_DATES,
                                &[
                                    ("birth", date(EventKind::Birth).into()),
                                    ("death", date(EventKind::Death).into()),
                                ],
                            );
                            list.push(
                                row![
                                    button(text(l.person_name(record)).size(14))
                                        .padding([2, 4])
                                        .style(theme::link)
                                        .on_press(Message::ShowPerson(*person)),
                                    space::horizontal(),
                                    selectable(dates).size(13).style(theme::muted),
                                    text(l.format(
                                        msg::STATS_AGE,
                                        &[("count", i64::from(*age).into())]
                                    ))
                                    .width(Length::Fixed(COUNT_WIDTH))
                                    .align_x(Horizontal::Right),
                                ]
                                .spacing(12)
                                .align_y(Alignment::Center),
                            )
                        }
                        None => list,
                    }
                });
        content = content.push(card(Some(l.text(msg::STATS_LONGEST_LIVES)), lives.into()));
    }
    section(title, help, content.into())
}

fn rankings<'a>(statistics: &Statistics, l: &Localizer) -> Element<'a, Message> {
    let rankings = &statistics.rankings;
    let lists = [
        (msg::STATS_LAST_NAMES, &rankings.last_names),
        (msg::STATS_FIRST_NAMES, &rankings.first_names),
        (msg::STATS_BIRTH_PLACES, &rankings.birth_places),
        (msg::STATS_DEATH_PLACES, &rankings.death_places),
        (msg::STATS_PROFESSIONS, &rankings.professions),
    ];
    let cards = lists
        .into_iter()
        .fold(row![].spacing(12), |cards, (id, entries)| {
            let most = entries.first().map_or(0, |(_, count)| *count);
            let body: Element<'a, Message> = if entries.is_empty() {
                text(l.text(msg::STATS_RANKING_EMPTY))
                    .size(14)
                    .style(theme::muted)
                    .into()
            } else {
                entries
                    .iter()
                    .fold(Column::new().spacing(6), |list, (name, count)| {
                        list.push(
                            row![
                                selectable(name.as_str()).size(14).width(Length::Fill),
                                text(l.integer(*count as u128))
                                    .size(14)
                                    .width(Length::Fixed(48.0))
                                    .align_x(Horizontal::Right),
                                bar(share(*count, most), SMALL_BAR_WIDTH),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        )
                    })
                    .into()
            };
            cards.push(
                container(column![text(l.text(id)).size(16).font(BOLD), body].spacing(10))
                    .padding(16)
                    .width(Length::Fixed(RANKING_WIDTH))
                    .style(theme::section_card),
            )
        });
    section(
        l.text(msg::STATS_RANKINGS),
        None,
        cards.wrap().vertical_spacing(12).into(),
    )
}

/// A titled group of figures, with an optional help text.
fn section<'a>(
    title: String,
    help: Option<String>,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut heading = column![text(title).size(20).font(BOLD)].spacing(4);
    if let Some(help) = help {
        heading = heading.push(text(help).size(13).style(theme::muted));
    }
    column![heading, body].spacing(12).into()
}

fn card<'a>(title: Option<String>, body: Element<'a, Message>) -> Element<'a, Message> {
    let mut content = column![].spacing(10);
    if let Some(title) = title {
        content = content.push(text(title).size(16).font(BOLD));
    }
    container(content.push(body))
        .padding(16)
        .width(Length::Fill)
        .style(theme::section_card)
        .into()
}

fn header_cell<'a>(label: String, width: Length) -> Element<'a, Message> {
    text(label).size(13).style(theme::muted).width(width).into()
}

/// A row with a label and a value on the right.
fn value_row<'a>(label: String, value: String) -> Element<'a, Message> {
    row![text(label).width(Length::Fill), selectable(value)]
        .spacing(12)
        .into()
}

/// A row with a label, a number, a bar and the share it is of `total`.
fn share_row<'a>(l: &Localizer, label: String, count: usize, total: usize) -> Element<'a, Message> {
    let part = share(count, total);
    row![
        text(label).width(Length::Fill),
        text(l.integer(count as u128))
            .width(Length::Fixed(COUNT_WIDTH))
            .align_x(Horizontal::Right),
        bar(part, BAR_WIDTH),
        text(l.percent(part))
            .width(Length::Fixed(PERCENT_WIDTH))
            .align_x(Horizontal::Right),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

/// An average age and the number of persons it is computed from.
fn average_cell<'a>(l: &Localizer, average: &Average) -> Element<'a, Message> {
    let content: Element<'a, Message> = match average.mean() {
        Some(mean) => column![
            text(years(l, mean)),
            text(l.format(
                msg::STATS_SAMPLE,
                &[
                    ("count", average.count.into()),
                    ("value", l.integer(average.count as u128).into()),
                ],
            ))
            .size(12)
            .style(theme::muted),
        ]
        .spacing(2)
        .into(),
        None => text(l.text(msg::STATS_NO_VALUE)).style(theme::muted).into(),
    };
    container(content).width(Length::FillPortion(2)).into()
}

fn years(l: &Localizer, mean: f64) -> String {
    l.format(msg::STATS_YEARS, &[("value", l.decimal(mean, 1).into())])
}

/// A horizontal bar filled to `share` (from 0 to 1). Anything above zero
/// stays visible.
fn bar<'a>(share: f64, width: f32) -> Element<'a, Message> {
    let filled = share.clamp(0.0, 1.0) as f32 * width;
    let filled = if share > 0.0 { filled.max(2.0) } else { 0.0 };
    container(
        container(
            space()
                .width(Length::Fixed(filled))
                .height(Length::Fixed(BAR_HEIGHT)),
        )
        .style(theme::bar_fill),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(BAR_HEIGHT))
    .style(theme::bar_track)
    .into()
}

/// `part` as a share of `total`, 0 when the total is 0.
fn share(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn event_kind_name(tree: &FamilyTree, kind: EventKind, l: &Localizer) -> String {
    let custom = match kind {
        EventKind::Custom(id) => tree
            .event_type(id)
            .map(|event_type| event_type.name.as_str()),
        _ => None,
    };
    l.event_kind(kind, custom)
}

#[cfg(test)]
mod tests {
    use geneiced_core::generator::{GeneratorConfig, generate};
    use geneiced_core::{History, Language};

    use super::*;

    #[test]
    fn incomplete_cards_are_listed_by_pages() {
        // The generated persons have no death date: most cards miss it.
        let tree = generate(GeneratorConfig::default()).unwrap();
        let document = Document::new(tree, History::DEFAULT_CAPACITY);
        let mut page = StatisticsView::default();
        page.refresh(
            &document,
            WarningChecks::on(0),
            CompletenessChecks::default(),
        );
        let total = page.statistics().unwrap().incomplete.cards.len();
        assert!(total > 2 * INCOMPLETE_PAGE, "{total} incomplete cards");
        let l = Localizer::new(Language::English);
        let shows = |page: &StatisticsView, label: &str| {
            iced_test::simulator(view(page, document.tree(), &l))
                .find(label)
                .is_ok()
        };
        assert!(shows(&page, "With a death date") && shows(&page, "Alive"));
        assert!(shows(&page, "Incomplete cards"));
        assert!(shows(&page, "Without a death date or “Is alive”"));
        let complete = page.statistics().unwrap().overview.persons - total;
        assert!(shows(&page, &complete.to_string()));
        assert!(shows(&page, "complete cards"));
        // The list is folded at first.
        assert!(shows(&page, &format!("{total} cards to complete")));
        assert!(shows(&page, "Show the list"));
        assert!(!shows(&page, &format!("50 of {total} shown")));
        page.update(Message::ToggleIncomplete);
        assert!(shows(&page, "Hide the list"));
        assert!(shows(&page, &format!("50 of {total} shown")));
        assert!(shows(&page, "Show 50 more"));
        page.update(Message::ShowMoreIncomplete);
        assert!(shows(&page, &format!("100 of {total} shown")));
        // The list stays as long while the tree does not change.
        page.refresh(
            &document,
            WarningChecks::on(0),
            CompletenessChecks::default(),
        );
        assert_eq!(page.incomplete_shown, 2 * INCOMPLETE_PAGE);
        page.update(Message::ToggleIncomplete);
        assert!(shows(&page, "Show the list"));
    }

    #[test]
    fn strict_completion_recomputes_and_rewords_the_incomplete_cards() {
        let tree = generate(GeneratorConfig::default()).unwrap();
        let document = Document::new(tree, History::DEFAULT_CAPACITY);
        let l = Localizer::new(Language::English);
        let shows = |page: &StatisticsView, label: &str| {
            iced_test::simulator(view(page, document.tree(), &l))
                .find(label)
                .is_ok()
        };
        let mut page = StatisticsView::default();
        page.refresh(
            &document,
            WarningChecks::on(0),
            CompletenessChecks::default(),
        );
        assert!(shows(&page, "Without a birth date"));
        assert!(!shows(&page, "Without an exact birth date"));

        let strict = CompletenessChecks { exact_dates: true };
        page.refresh(&document, WarningChecks::on(0), strict);
        assert_eq!(page.statistics().unwrap().incomplete.checks, strict);
        assert!(shows(&page, "Without an exact birth date"));
        assert!(shows(&page, "Without an exact death date or “Is alive”"));
        assert!(shows(&page, "With a marriage not exactly dated"));
        assert!(!shows(&page, "Without a birth date"));
    }

    #[test]
    fn shares_never_divide_by_zero() {
        assert_eq!(share(3, 0), 0.0);
        assert_eq!(share(1, 4), 0.25);
    }

    #[test]
    fn import_warnings_are_listed_when_there_are_some() {
        use geneiced_core::{
            Command, CommandKind, ImportIssue, ImportSubject, ImportWarning, Operation,
        };

        let tree = generate(GeneratorConfig::default()).unwrap();
        let root = tree.root();
        let mut document = Document::new(tree, History::DEFAULT_CAPACITY);
        let l = Localizer::new(Language::English);
        let mut page = StatisticsView::default();
        page.refresh(
            &document,
            WarningChecks::on(0),
            CompletenessChecks::default(),
        );
        let shows = |page: &StatisticsView, document: &Document, label: &str| {
            iced_test::simulator(view(page, document.tree(), &l))
                .find(label)
                .is_ok()
        };
        assert!(!shows(&page, &document, "Import warnings"));

        let warning = ImportWarning {
            id: ImportWarningId::from_raw(1),
            subject: ImportSubject::Picture(root),
            issue: ImportIssue::PictureNotImported,
            original: "C:/Photos/root.jpg".into(),
        };
        document
            .execute(Command::new(
                CommandKind::EditPerson,
                vec![Operation::InsertImportWarning(warning)],
            ))
            .unwrap();
        page.refresh(
            &document,
            WarningChecks::on(0),
            CompletenessChecks::default(),
        );
        assert!(shows(&page, &document, "Import warnings"));
        assert!(shows(&page, &document, "1 import warning to check"));
        page.update(Message::ToggleImportWarnings);
        assert!(shows(
            &page,
            &document,
            "The picture could not be imported: C:/Photos/root.jpg"
        ));
        // The "×" at the end of the warning asks the application to dismiss
        // it. A tall window, so that the list is visible.
        let mut ui = iced_test::Simulator::with_size(
            iced::Settings::default(),
            iced::Size::new(1200.0, 3000.0),
            view(&page, document.tree(), &l),
        );
        ui.click("×").unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::DismissImportWarning(id)] if *id == ImportWarningId::from_raw(1)
        ));
        page.update(Message::ToggleImportWarnings);
        assert!(!shows(
            &page,
            &document,
            "The picture could not be imported: C:/Photos/root.jpg"
        ));
    }
}
