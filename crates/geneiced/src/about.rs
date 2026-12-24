//! The About dialog: what Geneiced is, its version, licence and credits.

use std::path::{Path, PathBuf};

use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_update::{CURRENT, GENEICED};
use iced::widget::{Column, button, column, container, image, row, text};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::icons;
use crate::modal;
use crate::selectable::selectable;
use crate::theme;

/// The third-party licences, installed beside the program.
const THIRD_PARTY_LICENCES: &str = "THIRD-PARTY-LICENSES.html";
/// Side of the application icon in the dialog.
const PICTURE_SIZE: u32 = 64;
const WIDTH: f32 = 600.0;
/// Space between the edges of the dialog and its contents.
const PADDING: f32 = 24.0;
/// Text size of the credits.
const CREDIT_SIZE: f32 = 13.0;
/// Space between the label of a credit and its link.
const CREDIT_SPACING: f32 = 4.0;
/// Space on each side of the link of a credit, inside its button.
const CREDIT_LINK_PADDING: f32 = 4.0;

/// An icon made by someone else, with the credit its licence asks for.
struct Credit {
    /// What the icon is used for.
    label: MessageId,
    /// The credit, as its author asks for it (in English).
    text: &'static str,
    url: &'static str,
}

const CREDITS: [Credit; 9] = [
    Credit {
        label: msg::ABOUT_ICON_APPLICATION,
        text: "Dna icons created by Smashicons - Flaticon",
        url: "https://www.flaticon.com/free-icons/dna",
    },
    Credit {
        label: msg::ABOUT_ICON_FAN_CHART,
        text: "Chart analysis icons created by Ida Desi Mariana - Flaticon",
        url: "https://www.flaticon.com/free-icons/chart-analysis",
    },
    Credit {
        label: msg::ABOUT_ICON_FIT,
        text: "1080p full hd icons created by creative_designer - Flaticon",
        url: "https://www.flaticon.com/free-icons/1080p-full-hd",
    },
    Credit {
        label: msg::ABOUT_ICON_TREE_VIEW,
        text: "Family tree icons created by Magnific - Flaticon",
        url: "https://www.flaticon.com/free-icons/family-tree",
    },
    Credit {
        label: msg::ABOUT_ICON_OUTSIDE_PERSONS,
        text: "Unknown icons created by Luch Phou - Flaticon",
        url: "https://www.flaticon.com/free-icons/unknown",
    },
    Credit {
        label: msg::ABOUT_ICON_TIMELINE,
        text: "Timeline icons created by Magnific - Flaticon",
        url: "https://www.flaticon.com/free-icons/timeline",
    },
    Credit {
        label: msg::ABOUT_ICON_STATISTICS,
        text: "Statistics icons created by Magnific - Flaticon",
        url: "https://www.flaticon.com/free-icons/statistics",
    },
    Credit {
        label: msg::ABOUT_ICON_RELATIONSHIP,
        text: "Relationship icons created by Magnific - Flaticon",
        url: "https://www.flaticon.com/free-icons/relationship",
    },
    Credit {
        label: msg::ABOUT_ICON_NOTES,
        text: "Notes icons created by Pixel perfect - Flaticon",
        url: "https://www.flaticon.com/free-icons/notes",
    },
];

#[derive(Debug)]
pub struct About {
    picture: Option<image::Handle>,
    /// The third-party licences file, when it is installed.
    licences: Option<PathBuf>,
}

impl About {
    pub fn new() -> Self {
        Self {
            picture: icons::application_picture(PICTURE_SIZE),
            licences: installed_licences(),
        }
    }

    pub fn licences(&self) -> Option<&Path> {
        self.licences.as_deref()
    }

    pub fn view<'a>(&'a self, l: &Localizer) -> Element<'a, Message> {
        let mut heading = row![].spacing(16).align_y(Alignment::Center);
        if let Some(picture) = &self.picture {
            heading = heading.push(
                image(picture.clone())
                    .width(Length::Fixed(PICTURE_SIZE as f32))
                    .height(Length::Fixed(PICTURE_SIZE as f32)),
            );
        }
        heading = heading.push(
            column![
                text(l.text(msg::APP_TITLE)).size(26),
                selectable(l.format(msg::ABOUT_VERSION, &[("version", CURRENT.into())]))
                    .size(14)
                    .style(theme::muted),
            ]
            .spacing(2),
        );

        let link = |label: String, message: Message| {
            button(text(label).size(14))
                .padding([2, 4])
                .style(theme::link)
                .on_press(message)
        };
        let mut links = row![link(
            l.text(msg::ABOUT_PROJECT_PAGE),
            Message::OpenPage(GENEICED.page()),
        )]
        .spacing(12)
        .align_y(Alignment::Center);
        links = match self.licences {
            Some(_) => links.push(link(
                l.text(msg::ABOUT_THIRD_PARTY),
                Message::OpenThirdPartyLicences,
            )),
            // A program run from its build folder.
            None => links.push(
                text(l.text(msg::ABOUT_THIRD_PARTY_MISSING))
                    .size(12)
                    .style(theme::muted),
            ),
        };

        let credits = CREDITS
            .iter()
            .fold(Column::new().spacing(2), |credits, credit| {
                credits.push(
                    row![
                        text(l.text(credit.label)).size(CREDIT_SIZE),
                        button(text(credit.text).size(CREDIT_SIZE))
                            .padding([0.0, CREDIT_LINK_PADDING])
                            .style(theme::link)
                            .on_press(Message::OpenPage(credit.url.to_owned())),
                    ]
                    .spacing(CREDIT_SPACING)
                    .align_y(Alignment::Center),
                )
            });

        container(
            column![
                modal::title_bar(l, heading, Some(Message::CloseDialog)),
                text(l.text(msg::ABOUT_DESCRIPTION)).size(14),
                column![
                    selectable(copyright()).size(13),
                    text(l.text(msg::ABOUT_LICENCE)).size(13),
                ]
                .spacing(2),
                links,
                column![text(l.text(msg::ABOUT_ICONS)).size(15), credits].spacing(6),
            ]
            .spacing(16),
        )
        .padding(PADDING)
        .width(Length::Fixed(WIDTH))
        .style(theme::panel)
        .into()
    }
}

/// The third-party licences beside the running program, if installed.
fn installed_licences() -> Option<PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join(THIRD_PARTY_LICENCES);
    path.is_file().then_some(path)
}

/// The copyright line of the licence, such as `Copyright (c) 2026 Name`.
fn copyright() -> &'static str {
    include_str!("../../../LICENSE")
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("Copyright"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use geneiced_core::settings::Language;

    use super::*;
    use crate::measure;

    #[test]
    fn the_copyright_comes_from_the_licence() {
        assert!(copyright().starts_with("Copyright (c) "), "{}", copyright());
    }

    #[test]
    fn the_credits_link_to_their_pages() {
        for credit in &CREDITS {
            assert!(
                credit
                    .url
                    .starts_with("https://www.flaticon.com/free-icons/")
            );
            assert!(credit.text.ends_with(" - Flaticon"));
        }
    }

    /// Each credit, its label and its link, holds on one line of the dialog
    /// in both languages.
    #[test]
    fn every_credit_fits_on_one_line() {
        let width = |content: &str| measure::text_width(content, CREDIT_SIZE, iced::Font::DEFAULT);
        for language in Language::ALL {
            let l = Localizer::new(language);
            for credit in &CREDITS {
                let label = l.text(credit.label);
                let line =
                    width(&label) + CREDIT_SPACING + width(credit.text) + 2.0 * CREDIT_LINK_PADDING;
                assert!(
                    line <= WIDTH - 2.0 * PADDING,
                    "{label} {}: {line} wide",
                    credit.text
                );
            }
        }
    }
}
