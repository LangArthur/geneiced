//! Layout of the relationship calculator page and drawing of the chain
//! diagram.

use geneiced_core::kinship::{Chain, ChainNode, Kinship, Tie};
use geneiced_core::{EventKind, FamilyTree, PersonId, Sex};
use geneiced_i18n::{Localizer, msg};
use geneiced_layout::ChainLayout;
use iced::widget::canvas::{Frame, Geometry, Path, Program, Stroke};
use iced::widget::{
    Column, Text, button, canvas, column, container, pin, row, scrollable, space, stack, text,
    text_input,
};
use iced::{Alignment, Element, Length, Pixels, Point, Rectangle, Renderer, Theme, mouse};

use super::{CardLabel, KinshipView, Message, Side, chain_config, metrics, peak, valley};
use crate::drop_down::drop_down;
use crate::person_search;
use crate::selectable::selectable;
use crate::theme;
use crate::tree_page::labels::BOLD;

pub const FIRST_INPUT: &str = "kinship-first";
pub const SECOND_INPUT: &str = "kinship-second";
/// The chain diagram.
pub const DIAGRAM: &str = "kinship-diagram";
const PAGE_MAX_WIDTH: f32 = 1100.0;
/// Size of the dates under the field of a person.
const YEARS_SIZE: f32 = 12.0;
const LINE_WIDTH: f32 = 2.0;

/// The title on the left, then the persons, the result and the chain
/// centred under it.
pub fn view<'a>(
    page: &'a KinshipView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let pickers = row![
        picker(page, Side::First, tree, l),
        container(
            button(text(l.text(msg::KINSHIP_SWAP)).size(14))
                .padding([6, 12])
                .style(theme::secondary)
                .on_press(Message::Swap)
        )
        .padding(iced::Padding {
            top: 26.0,
            ..iced::Padding::ZERO
        }),
        picker(page, Side::Second, tree, l),
    ]
    .spacing(16);
    let content = column![pickers, result(page, tree, l)]
        .spacing(24)
        .max_width(PAGE_MAX_WIDTH)
        .align_x(Alignment::Center);
    let body = column![
        text(l.text(msg::NAV_RELATIONSHIP)).size(28),
        container(content).center_x(Length::Fill),
    ]
    .spacing(24);
    scrollable(container(body).padding(32).width(Length::Fill))
        .style(theme::scrolling)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The search field of a person, the chosen person's dates, and the
/// results while searching.
fn picker<'a>(
    page: &'a KinshipView,
    side: Side,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let (label, id) = match side {
        Side::First => (l.text(msg::KINSHIP_FIRST), FIRST_INPUT),
        Side::Second => (l.text(msg::KINSHIP_SECOND), SECOND_INPUT),
    };
    let search = page.search(side);
    let input = text_input(&l.text(msg::TREE_SEARCH_PLACEHOLDER), &search.query)
        .id(id)
        .on_input(move |query| Message::Search(side, query))
        .on_submit(Message::Submit(side))
        .padding([6, 10])
        .width(Length::Fixed(person_search::RESULTS_WIDTH));
    let results = search.open.then(|| {
        person_search::results(search, tree, l, move |person| Message::Choose(side, person))
    });
    let dates = page.person(side).map(|person| {
        page.labels
            .get(&person)
            .map_or_else(|| years(tree, person, l), |label| label.years.clone())
    });
    // A line of dates, empty until a person is chosen.
    let line = text::LineHeight::default().to_absolute(Pixels(YEARS_SIZE));
    column![
        text(label).size(13).style(theme::muted),
        drop_down(input, results),
        container(
            text(dates.unwrap_or_default())
                .size(YEARS_SIZE)
                .style(theme::muted)
        )
        .height(Length::Fixed(line.0)),
    ]
    .spacing(4)
    .into()
}

fn years(tree: &FamilyTree, person: PersonId, l: &Localizer) -> String {
    let year = |kind| {
        tree.unique_event(person, kind).map_or_else(
            || l.text(msg::DATE_SHORT_UNKNOWN),
            |event| l.short_date(&event.date),
        )
    };
    l.format(
        msg::STATS_DATES,
        &[
            ("birth", year(EventKind::Birth).into()),
            ("death", year(EventKind::Death).into()),
        ],
    )
}

/// A text of the result, centred in its width.
fn centred<'a>(content: String) -> Text<'a> {
    text(content).width(Length::Fill).align_x(Alignment::Center)
}

fn name(tree: &FamilyTree, person: PersonId, l: &Localizer) -> String {
    tree.person(person)
        .map_or_else(|| l.text(msg::UNKNOWN), |record| l.person_name(record))
}

fn sex(tree: &FamilyTree, person: PersonId) -> Sex {
    tree.person(person)
        .map_or(Sex::Unknown, |record| record.sex)
}

/// The names of a node of a chain: one person, or both of a couple.
fn node_names(tree: &FamilyTree, node: ChainNode, l: &Localizer) -> (usize, String) {
    match node {
        ChainNode::Person(person) => (1, name(tree, person, l)),
        ChainNode::Couple(a, b) => (
            2,
            l.format(
                msg::KINSHIP_COUPLE,
                &[
                    ("first", name(tree, a, l).into()),
                    ("second", name(tree, b, l).into()),
                ],
            ),
        ),
    }
}

fn result<'a>(
    page: &'a KinshipView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let (Some(first), Some(second), Some(kinship)) = (page.first, page.second, &page.kinship)
    else {
        return card(
            centred(l.text(msg::KINSHIP_CHOOSE))
                .style(theme::muted)
                .into(),
        );
    };
    let (first_name, second_name) = (name(tree, first, l), name(tree, second, l));
    let statements = |tie: &Tie| -> Column<'a, Message> {
        column![
            selectable(l.relation_sentence(
                &first_name,
                &second_name,
                tie.relation,
                sex(tree, second)
            ))
            .size(18)
            .font(BOLD)
            .width(Length::Fill)
            .align_x(Alignment::Center),
            selectable(l.relation_sentence(
                &second_name,
                &first_name,
                tie.inverse,
                sex(tree, first)
            ))
            .size(14)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        ]
        .spacing(4)
    };
    let mut content = match kinship {
        Kinship::SamePerson => column![centred(l.text(msg::KINSHIP_SAME_PERSON)).size(18)],
        Kinship::Blood { ties, omitted } => {
            let mut content = column![].spacing(12);
            if ties.len() > 1 {
                content = content.push(centred(l.format(
                    msg::KINSHIP_TIES,
                    &[("count", (ties.len() + omitted).into())],
                )));
                content = content.push(tie_list(page, ties, tree, l));
            }
            if *omitted > 0 {
                content = content.push(
                    centred(l.format(msg::KINSHIP_OMITTED, &[("count", (*omitted).into())]))
                        .size(13)
                        .style(theme::muted),
                );
            }
            if let Some(tie) = ties.get(page.selected) {
                content = content.push(statements(tie));
                if let Some(node) = peak(&tie.chain) {
                    let (count, names) = node_names(tree, node, l);
                    content = content.push(
                        selectable(l.format(
                            msg::KINSHIP_COMMON_ANCESTORS,
                            &[("count", count.into()), ("names", names.into())],
                        ))
                        .size(14)
                        .style(theme::muted)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                    );
                }
            }
            content
        }
        Kinship::Affinity(tie) => statements(tie).push(
            centred(l.text(msg::KINSHIP_NO_BLOOD))
                .size(14)
                .style(theme::muted),
        ),
        Kinship::Unrelated { chain } => {
            // Without any chain, the two persons are not even linked through
            // families: one of them is an outside person.
            let sentence = match chain {
                Some(_) => msg::KINSHIP_UNRELATED,
                None => msg::KINSHIP_UNKNOWN,
            };
            let mut content = column![
                selectable(l.format(
                    sentence,
                    &[
                        ("first", first_name.clone().into()),
                        ("second", second_name.clone().into()),
                    ],
                ))
                .size(18)
                .font(BOLD)
                .width(Length::Fill)
                .align_x(Alignment::Center)
            ]
            .spacing(4);
            if let Some(ChainNode::Person(descendant)) = chain.as_ref().and_then(valley) {
                content = content.push(
                    selectable(l.format(
                        msg::KINSHIP_COMMON_DESCENDANT,
                        &[("name", name(tree, descendant, l).into())],
                    ))
                    .size(14)
                    .style(theme::muted)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                );
            }
            content
        }
    }
    .spacing(12);
    if let (Some(chain), Some(layout)) = (page.chain(), &page.layout) {
        content = content.push(
            column![
                centred(l.text(msg::KINSHIP_CHAIN_HELP))
                    .size(13)
                    .style(theme::muted),
                diagram(page, chain, layout, tree, (first, second)),
            ]
            .spacing(8),
        );
    }
    card(content.into())
}

/// The ties between two blood relatives, the chosen one highlighted, their
/// texts centred.
fn tie_list<'a>(
    page: &'a KinshipView,
    ties: &[Tie],
    tree: &FamilyTree,
    l: &Localizer,
) -> Element<'a, Message> {
    let second_sex = page.second.map_or(Sex::Unknown, |person| sex(tree, person));
    ties.iter()
        .enumerate()
        .fold(Column::new().spacing(2), |list, (index, tie)| {
            let mut entry =
                column![centred(capitalized(&l.relation(tie.relation, second_sex))).size(14)];
            if let Some(node) = peak(&tie.chain) {
                let (count, names) = node_names(tree, node, l);
                entry = entry.push(
                    centred(l.format(
                        msg::KINSHIP_COMMON_ANCESTORS,
                        &[("count", count.into()), ("names", names.into())],
                    ))
                    .size(12),
                );
            }
            list.push(
                button(entry.spacing(2))
                    .width(Length::Fill)
                    .padding([6, 10])
                    .style(theme::list_entry(index == page.selected))
                    .on_press(Message::SelectTie(index)),
            )
        })
        .into()
}

/// The text with its first letter in upper case.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn card<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .padding(20)
        .width(Length::Fill)
        .style(theme::section_card)
        .into()
}

/// The chain as cards linked by lines, older generations above, centred in
/// the result; it scrolls sideways when wider than the page.
fn diagram<'a>(
    page: &'a KinshipView,
    chain: &'a Chain,
    layout: &'a ChainLayout,
    tree: &'a FamilyTree,
    ends: (PersonId, PersonId),
) -> Element<'a, Message> {
    let config = chain_config();
    let width = Length::Fixed(layout.size.width);
    let height = Length::Fixed(layout.size.height);
    let mut layers: Vec<Element<'a, Message>> = vec![
        canvas(Links { chain, layout })
            .width(width)
            .height(height)
            .into(),
    ];
    for (node, rect) in chain.nodes().iter().zip(&layout.cards) {
        let persons: Vec<PersonId> = node.persons().collect();
        for (index, person) in persons.into_iter().enumerate() {
            let x = rect.x + index as f32 * (config.card.width + config.column_gap);
            let emphasized = person == ends.0 || person == ends.1;
            layers.push(
                pin(person_card(
                    page.labels.get(&person),
                    tree,
                    person,
                    emphasized,
                ))
                .x(x)
                .y(rect.y)
                .into(),
            );
        }
    }
    let diagram = container(stack(layers).width(width).height(height))
        .padding([4, 0])
        .id(DIAGRAM);
    // As wide as the diagram, at most the width of the result.
    let scrolled = scrollable(diagram)
        .style(theme::scrolling)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        ))
        .width(Length::Shrink);
    container(scrolled).center_x(Length::Fill).into()
}

fn person_card<'a>(
    label: Option<&CardLabel>,
    tree: &FamilyTree,
    person: PersonId,
    emphasized: bool,
) -> Element<'a, Message> {
    let (name, years) = label.map_or_else(Default::default, |label| {
        (label.name.clone(), label.years.clone())
    });
    let content = column![
        text(name).size(metrics::NAME_SIZE).font(BOLD),
        text(years).size(metrics::YEARS_SIZE).style(theme::muted),
        space::vertical(),
    ]
    .spacing(2);
    button(content)
        .padding(metrics::CARD_PADDING)
        .width(Length::Fixed(metrics::CARD_WIDTH))
        .height(Length::Fixed(metrics::CARD_HEIGHT))
        .style(theme::chain_card(sex(tree, person), emphasized))
        .on_press(Message::ShowPerson(person))
        .into()
}

/// The lines of the diagram, under its cards.
#[derive(Debug)]
struct Links<'a> {
    chain: &'a Chain,
    layout: &'a ChainLayout,
}

impl Program<Message> for Links<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let colors = theme::tree_colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        let stroke = Stroke::default()
            .with_width(LINE_WIDTH)
            .with_color(colors.line);
        let point = |point: &geneiced_layout::Point| Point::new(point.x, point.y);
        for link in &self.layout.links {
            let path = Path::new(|builder| {
                let mut points = link.iter();
                if let Some(start) = points.next() {
                    builder.move_to(point(start));
                    for next in points {
                        builder.line_to(point(next));
                    }
                }
            });
            frame.stroke(&path, stroke);
        }
        // A couple: a line between both cards, down to the lines below.
        let config = chain_config();
        for (node, rect) in self.chain.nodes().iter().zip(&self.layout.cards) {
            if matches!(node, ChainNode::Couple(..)) {
                let middle = rect.y + rect.height / 2.0;
                let center = rect.x + rect.width / 2.0;
                let path = Path::new(|builder| {
                    builder.move_to(Point::new(rect.x + config.card.width, middle));
                    builder.line_to(Point::new(rect.right() - config.card.width, middle));
                    builder.move_to(Point::new(center, middle));
                    builder.line_to(Point::new(center, rect.bottom()));
                });
                frame.stroke(&path, stroke);
            }
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalization_keeps_the_rest_of_the_text() {
        assert_eq!(capitalized("second cousin"), "Second cousin");
        assert_eq!(capitalized("éloïse"), "Éloïse");
        assert_eq!(capitalized(""), "");
    }
}
