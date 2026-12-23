//! The settings dialog: language, theme, what the cards show, undo history,
//! data warnings, complete cards and the update check. Every change is
//! applied and saved at once.

use geneiced_core::{
    Language, LongNames, NameOrder, Settings, ThemePreference, WarningKind, WarningKinds,
};
use geneiced_i18n::{MessageId, msg};
use iced::widget::{button, column, radio, row, space, text, text_input};
use iced::{Element, Length, Padding};

use crate::app::{App, Message, ParentAgesProblem};
use crate::check::check;
use crate::modal::{self, Height};
use crate::theme;

const WIDTH: f32 = 680.0;
/// The choice of how every first name fits, set in under its tick.
const LONG_NAMES_INDENT: f32 = 28.0;

/// The settings dialog.
pub fn view(app: &App) -> Element<'_, Message> {
    let l = app.localizer();
    let settings = app.settings();
    let section = |title: String, body: Element<'static, Message>| {
        column![text(title).size(17), body].spacing(8)
    };

    let languages = Language::ALL
        .into_iter()
        .fold(row![].spacing(24), |row, language| {
            row.push(radio(
                l.language_name(language),
                language,
                Some(settings.language),
                Message::LanguageSelected,
            ))
        });
    let themes = ThemePreference::ALL
        .into_iter()
        .fold(row![].spacing(24), |row, preference| {
            let label = match preference {
                ThemePreference::Light => l.text(msg::SETTINGS_THEME_LIGHT),
                ThemePreference::Dark => l.text(msg::SETTINGS_THEME_DARK),
            };
            row.push(radio(
                label,
                preference,
                Some(app.effective_theme()),
                Message::ThemeSelected,
            ))
        });
    // A tick, then the help under it.
    let option =
        |label: MessageId, help: Option<MessageId>, on: bool, toggled: fn(bool) -> Message| {
            let mut content = column![check(l.text(label), on, toggled),].spacing(6);
            if let Some(help) = help {
                content = content.push(text(l.text(help)).size(13).style(theme::muted));
            }
            content
        };
    let display = settings.card_display;
    let orders = NameOrder::ALL
        .into_iter()
        .fold(row![].spacing(24), |row, order| {
            let label = match order {
                NameOrder::LastNameFirst => l.text(msg::SETTINGS_NAME_ORDER_LAST_NAME),
                NameOrder::FirstNamesFirst => l.text(msg::SETTINGS_NAME_ORDER_FIRST_NAMES),
            };
            row.push(radio(
                label,
                order,
                Some(display.name_order),
                Message::NameOrderSelected,
            ))
        });
    let mut cards = column![
        option(
            msg::SETTINGS_SHOW_MARRIED_NAME,
            Some(msg::SETTINGS_SHOW_MARRIED_NAME_HELP),
            display.married_name,
            Message::MarriedNameToggled,
        ),
        option(
            msg::SETTINGS_HIDE_ALIVE,
            Some(msg::SETTINGS_HIDE_ALIVE_HELP),
            display.hide_alive_when_too_old,
            Message::HideAliveToggled,
        ),
        column![text(l.text(msg::SETTINGS_NAME_ORDER)), orders].spacing(8),
        option(
            msg::SETTINGS_SHOW_ALL_FIRST_NAMES,
            None,
            display.all_first_names,
            Message::AllFirstNamesToggled,
        ),
    ]
    .spacing(12);
    // How every first name fits, under its tick, while it is ticked.
    if display.all_first_names {
        let modes = LongNames::ALL
            .into_iter()
            .fold(row![].spacing(24), |row, mode| {
                let label = match mode {
                    LongNames::GrowCard => l.text(msg::SETTINGS_LONG_NAMES_GROW),
                    LongNames::ShrinkText => l.text(msg::SETTINGS_LONG_NAMES_SHRINK),
                };
                row.push(
                    radio(
                        label,
                        mode,
                        Some(display.long_names),
                        Message::LongNamesSelected,
                    )
                    .size(16)
                    .text_size(14),
                )
            });
        cards = cards.push(
            column![text(l.text(msg::SETTINGS_LONG_NAMES)).size(14), modes]
                .spacing(8)
                .padding(Padding::ZERO.left(LONG_NAMES_INDENT)),
        );
    }

    let range = Settings::UNDO_HISTORY_SIZE_RANGE;
    let undo = column![
        text_input("", app.undo_history_size_draft())
            .on_input(Message::UndoHistorySizeChanged)
            .padding(8)
            .width(Length::Fixed(120.0)),
        text(l.format(
            msg::SETTINGS_UNDO_HISTORY_HELP,
            &[
                ("min", (*range.start()).into()),
                ("max", (*range.end()).into()),
            ],
        ))
        .size(13)
        .style(theme::muted),
    ]
    .spacing(6);

    let (youngest, oldest) = app.parent_age_drafts();
    let age_input = |label: String, draft: &str, is_oldest: bool| {
        column![
            text(label).size(13),
            text_input("", draft)
                .on_input(move |draft| Message::ParentAgeChanged {
                    oldest: is_oldest,
                    draft,
                })
                .padding(8)
                .width(Length::Fixed(120.0)),
        ]
        .spacing(4)
    };
    let mut parent_ages = column![
        text(l.text(msg::SETTINGS_PARENT_AGES)).size(15),
        row![
            age_input(l.text(msg::SETTINGS_PARENT_YOUNGEST), youngest, false),
            age_input(l.text(msg::SETTINGS_PARENT_OLDEST), oldest, true),
        ]
        .spacing(16),
    ]
    .spacing(6);
    if let Err(problem) = app.typed_parent_ages() {
        let message = match problem {
            ParentAgesProblem::Missing => msg::SETTINGS_PARENT_AGES_MISSING,
            ParentAgesProblem::NotInOrder => msg::SETTINGS_PARENT_AGES_ORDER,
        };
        let used = settings.parent_ages;
        let explanation = l.format(
            message,
            &[
                ("youngest", i64::from(used.youngest()).into()),
                ("oldest", i64::from(used.oldest()).into()),
            ],
        );
        parent_ages = parent_ages.push(text(explanation).size(13).style(theme::error_text));
    }
    let parent_ages = parent_ages.push(
        text(l.text(msg::SETTINGS_PARENT_AGES_HELP))
            .size(13)
            .style(theme::muted),
    );

    // Buttons ticking or unticking every kind (disabled when nothing would
    // change), a tick per kind of data warning, then the ages the parent
    // checks use.
    let all_button = |label: MessageId, kinds: WarningKinds, on: bool| {
        button(text(l.text(label)).size(13))
            .padding([4, 10])
            .style(button::secondary)
            .on_press_maybe(
                (settings.warning_kinds != kinds).then_some(Message::AllWarningsToggled(on)),
            )
    };
    let warnings = WarningKind::ALL
        .into_iter()
        .fold(
            column![
                text(l.text(msg::SETTINGS_WARNINGS_HELP))
                    .size(13)
                    .style(theme::muted),
                row![
                    all_button(msg::SETTINGS_WARNINGS_TICK_ALL, WarningKinds::ALL, true),
                    all_button(msg::SETTINGS_WARNINGS_UNTICK_ALL, WarningKinds::NONE, false),
                ]
                .spacing(8),
            ]
            .spacing(8),
            |list, kind| {
                list.push(check(
                    l.text(warning_kind_label(kind)),
                    settings.warning_kinds.contains(kind),
                    move |on| Message::WarningToggled(kind, on),
                ))
            },
        )
        .push(space().height(8))
        .push(parent_ages);

    let completion = option(
        msg::SETTINGS_STRICT_COMPLETION,
        Some(msg::SETTINGS_STRICT_COMPLETION_HELP),
        settings.strict_completion,
        Message::StrictCompletionToggled,
    );

    let updates = column![check(
        l.text(msg::SETTINGS_CHECK_UPDATES),
        settings.check_for_updates,
        Message::CheckForUpdatesToggled,
    ),]
    .spacing(6);

    let sections = column![
        section(l.text(msg::SETTINGS_LANGUAGE), languages.into()),
        section(l.text(msg::SETTINGS_THEME), themes.into()),
        section(l.text(msg::SETTINGS_CARDS), cards.into()),
        section(l.text(msg::SETTINGS_UNDO_HISTORY), undo.into()),
        section(l.text(msg::SETTINGS_WARNINGS), warnings.into()),
        section(l.text(msg::SETTINGS_COMPLETION), completion.into()),
        section(l.text(msg::SETTINGS_UPDATES), updates.into()),
    ]
    .spacing(28);
    modal::frame(
        l,
        l.text(msg::SETTINGS_TITLE),
        sections,
        Vec::new(),
        WIDTH,
        Height::Scrolling,
        Some(Message::CloseDialog),
    )
}

/// The label of the tick turning `kind` on or off.
fn warning_kind_label(kind: WarningKind) -> MessageId {
    match kind {
        WarningKind::DeathBeforeBirth => msg::SETTINGS_WARNING_DEATH_BEFORE_BIRTH,
        WarningKind::EventBeforeBirth => msg::SETTINGS_WARNING_EVENT_BEFORE_BIRTH,
        WarningKind::EventAfterDeath => msg::SETTINGS_WARNING_EVENT_AFTER_DEATH,
        WarningKind::ParentBornAfterChild => msg::SETTINGS_WARNING_PARENT_BORN_AFTER_CHILD,
        WarningKind::ParentTooYoung => msg::SETTINGS_WARNING_PARENT_TOO_YOUNG,
        WarningKind::ParentTooOld => msg::SETTINGS_WARNING_PARENT_TOO_OLD,
        WarningKind::ParentDiedBeforeBirth => msg::SETTINGS_WARNING_PARENT_DIED_BEFORE_BIRTH,
        WarningKind::DuplicateEvent => msg::SETTINGS_WARNING_DUPLICATE_EVENT,
        WarningKind::AliveTooOld => msg::SETTINGS_WARNING_ALIVE_TOO_OLD,
    }
}
