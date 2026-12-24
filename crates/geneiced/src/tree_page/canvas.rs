//! Drawing of the tree view, and the pointer interactions on it.
//!
//! Only the cards and lines inside the viewport are drawn, and the level of
//! detail drops when zooming out (no text, then plain blocks), so that panning
//! and zooming stay smooth on huge trees.

use geneiced_core::{
    CompletenessIndex, DuplicateIndex, FamilyTree, NameOrder, PersonId, Sex, WarningIndex,
};
use geneiced_i18n::{Localizer, msg};
use geneiced_layout::{Camera, NodeId, Rect, TreeLayout};
use iced::advanced::mouse::Click;
use iced::advanced::mouse::click::Kind;
use iced::widget::canvas::{Action, Event, Frame, Geometry, Path, Program, Stroke, Text};
use iced::widget::image;
use iced::{
    Color, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, alignment, mouse, window,
};

use super::labels::{BOLD, CardText, Labels};
use super::metrics;
use super::{Message, layout_size};
use crate::click::PendingClick;
use crate::pictures::Pictures;
use crate::theme::{self, TreeColors};

/// Below this zoom, card texts are unreadable: only the last name is drawn,
/// in a larger font.
pub(super) const TEXT_MIN_ZOOM: f32 = 0.45;
/// Below this zoom, even the last name is unreadable and not drawn.
pub(super) const NAME_MIN_ZOOM: f32 = 0.3;
/// Below this zoom, cards are plain blocks.
const DETAIL_MIN_ZOOM: f32 = 0.2;
/// Height of a line of text, relative to its font size (iced's default).
const LINE_HEIGHT: f32 = 1.3;
/// Zoom factor of one wheel notch.
const WHEEL_STEP: f32 = 1.2;
/// Pixels of a high-precision scroll counted as one notch.
const PIXELS_PER_NOTCH: f32 = 50.0;

/// The tree view drawn on a canvas.
#[derive(Debug)]
pub struct TreeCanvas<'a> {
    pub layout: &'a TreeLayout,
    pub tree: &'a FamilyTree,
    pub camera: Camera,
    pub labels: &'a Labels,
    pub localizer: &'a Localizer,
    pub pictures: &'a Pictures,
    pub warnings: &'a WarningIndex,
    pub duplicates: &'a DuplicateIndex,
    pub completeness: &'a CompletenessIndex,
    pub hovered: Option<NodeId>,
    /// Changes whenever the layout is rebuilt, so that node identifiers kept
    /// by the canvas are forgotten.
    pub revision: u64,
    /// The size of the view the page knows; another one is reported to it.
    /// Not kept in the state of the canvas, which outlives the page when
    /// another tree is opened.
    pub viewport: Option<Size>,
}

#[derive(Debug, Default)]
pub struct CanvasState {
    revision: u64,
    hovered: Option<NodeId>,
    /// Last pointer position while the tree is dragged.
    drag: Option<Point>,
    last_click: Option<Click>,
    /// A press on a card that opens its full card if it is a click.
    click: Option<PendingClick<NodeId>>,
}

impl TreeCanvas<'_> {
    fn viewport(bounds: Rectangle) -> geneiced_layout::Size {
        layout_size(bounds.size())
    }

    /// The node under a position of the viewport.
    fn node_at(&self, position: Point, bounds: Rectangle) -> Option<NodeId> {
        let point = self.camera.to_layout(
            geneiced_layout::Point::new(position.x, position.y),
            Self::viewport(bounds),
        );
        self.layout.node_at(point)
    }

    /// The repeated-node marker under a position of the viewport.
    fn marker_at(&self, position: Point, bounds: Rectangle) -> Option<NodeId> {
        if self.camera.zoom() < TEXT_MIN_ZOOM {
            return None;
        }
        let point = self.camera.to_layout(
            geneiced_layout::Point::new(position.x, position.y),
            Self::viewport(bounds),
        );
        let area = Rect::new(point.x, point.y, 0.0, 0.0).expanded(metrics::PILL_HEIGHT);
        self.layout.nodes_in(area).find(|id| {
            self.layout.node(*id).is_some_and(|node| {
                !self.layout.occurrences(node.person).is_empty()
                    && repeated_marker(node.rect).contains(point)
            })
        })
    }

    fn hovered_at(&self, cursor: mouse::Cursor, bounds: Rectangle) -> Option<NodeId> {
        cursor
            .position_in(bounds)
            .and_then(|position| self.node_at(position, bounds))
    }
}

/// The zoom asked by a wheel turn over `position` of the view, `None` for
/// a turn too small to count.
pub(super) fn zoom_message(
    delta: &mouse::ScrollDelta,
    position: Point,
    bounds: Rectangle,
) -> Option<Message> {
    let notches = match delta {
        mouse::ScrollDelta::Lines { y, .. } => *y,
        mouse::ScrollDelta::Pixels { y, .. } => y / PIXELS_PER_NOTCH,
    };
    if notches == 0.0 {
        return None;
    }
    let anchor = Vector::new(
        position.x - bounds.width / 2.0,
        position.y - bounds.height / 2.0,
    );
    Some(Message::Zoom {
        factor: WHEEL_STEP.powf(notches),
        anchor,
    })
}

/// Rectangle of the repeated-node marker of a card, in layout units: a pill
/// across the bottom edge, on the right.
fn repeated_marker(card: Rect) -> Rect {
    Rect::new(
        card.right() - metrics::PADDING - metrics::MARKER_WIDTH,
        card.bottom() - metrics::PILL_HEIGHT / 2.0,
        metrics::MARKER_WIDTH,
        metrics::PILL_HEIGHT,
    )
}

impl Program<Message> for TreeCanvas<'_> {
    type State = CanvasState;

    fn update(
        &self,
        state: &mut CanvasState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        if state.revision != self.revision {
            state.revision = self.revision;
            state.hovered = None;
            state.last_click = None;
            state.click = None;
        }
        // Checked on window events only, so that no pointer event is lost.
        if matches!(event, Event::Window(_)) && self.viewport != Some(bounds.size()) {
            return Some(Action::publish(Message::Viewport(bounds.size())));
        }
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(last) = state.drag {
                    let position = cursor.position()?;
                    state.drag = Some(position);
                    state.click = state.click.and_then(|click| click.moved(position));
                    let delta = position - last;
                    return Some(Action::publish(Message::Pan(delta)).and_capture());
                }
                self.publish_hover(state, cursor, bounds)
            }
            // The camera may have moved under a still pointer.
            Event::Window(window::Event::RedrawRequested(_)) => {
                if state.drag.is_some() {
                    return None;
                }
                self.publish_hover(state, cursor, bounds)
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hovered.take()?;
                Some(Action::publish(Message::Hover(None)))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                if let Some(node) = self.marker_at(position, bounds) {
                    return Some(Action::publish(Message::NextOccurrence(node)).and_capture());
                }
                let click = Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                let node = self.node_at(position, bounds);
                if click.kind() == Kind::Double
                    && let Some(node) = node
                {
                    state.drag = None;
                    state.click = None;
                    return Some(Action::publish(Message::SelectNode(node)).and_capture());
                }
                state.drag = cursor.position();
                state.click = state
                    .drag
                    .zip(node)
                    .map(|(origin, node)| PendingClick::new(origin, node));
                Some(Action::publish(Message::Pressed).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                state.drag = None;
                state.click = None;
                let message = match self.node_at(position, bounds) {
                    Some(node) => Message::ContextMenu { node, position },
                    None => Message::BackgroundMenu { position },
                };
                Some(Action::publish(message).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag.take()?;
                Some(match state.click.take() {
                    Some(click) => Action::publish(Message::OpenCard(click.target())).and_capture(),
                    None => Action::capture(),
                })
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let position = cursor.position_in(bounds)?;
                zoom_message(delta, position, bounds)
                    .map(|message| Action::publish(message).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &CanvasState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let colors = theme::tree_colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), colors.canvas);

        let viewport = Self::viewport(bounds);
        let zoom = self.camera.zoom();
        // Markers and rings overflow the cards a little.
        let visible = self.camera.visible(viewport).expanded(metrics::PILL_HEIGHT);

        let thickness = (metrics::LINE * zoom).max(1.0);
        for segment in self.layout.segments_in(visible) {
            let from = self.camera.to_screen(segment.from, viewport);
            let to = self.camera.to_screen(segment.to, viewport);
            let top_left = Point::new(
                from.x.min(to.x) - thickness / 2.0,
                from.y.min(to.y) - thickness / 2.0,
            );
            let size = Size::new(
                (from.x - to.x).abs() + thickness,
                (from.y - to.y).abs() + thickness,
            );
            frame.fill_rectangle(top_left, size, colors.line);
        }

        let selected = self.layout.selected();
        for id in self.layout.nodes_in(visible) {
            let Some(node) = self.layout.node(id) else {
                continue;
            };
            let rect = self.camera.rect_to_screen(node.rect, viewport);
            let card = Rectangle::new(
                Point::new(rect.x, rect.y),
                Size::new(rect.width, rect.height),
            );
            let sex = self
                .tree
                .person(node.person)
                .map_or(Sex::Unknown, |person| person.sex);
            let style = CardStyle {
                colors: &colors,
                sex,
                selected: id == selected,
                hovered: self.hovered == Some(id),
                zoom,
            };
            if zoom < DETAIL_MIN_ZOOM {
                draw_block(&mut frame, card, &style);
                continue;
            }
            let picture = (zoom >= NAME_MIN_ZOOM)
                .then(|| self.labels.get(node.person))
                .flatten()
                .and_then(|texts| texts.picture.as_ref());
            draw_card_body(&mut frame, card, &style, self.pictures, picture);
            if zoom < NAME_MIN_ZOOM {
                continue;
            }
            if zoom < TEXT_MIN_ZOOM {
                self.draw_overview_name(&mut frame, card, node.person, &colors, zoom);
                continue;
            }
            if let Some(texts) = self.labels.get(node.person) {
                let order = self.labels.name_order();
                draw_card_texts(&mut frame, card, texts, order, &colors, zoom);
            }
            if let Some(sosa) = &node.sosa {
                let label = self
                    .localizer
                    .format(msg::CARD_SOSA, &[("number", sosa.to_string().into())]);
                draw_sosa(&mut frame, card, &label, &style);
            }
            let marks = CardMarks {
                warning: self.warnings.has_warnings(node.person),
                duplicate: self.duplicates.is_suspected(self.tree, node.person),
                complete: self.completeness.is_complete(node.person),
            };
            draw_card_marks(&mut frame, card, marks, &colors, zoom);
            let occurrences = self.layout.occurrences(node.person);
            if let Some(position) = occurrences.iter().position(|other| *other == id) {
                let label = format!("{}/{}", position + 1, occurrences.len());
                let marker = self
                    .camera
                    .rect_to_screen(repeated_marker(node.rect), viewport);
                draw_marker(&mut frame, marker, &label, &colors, zoom);
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &CanvasState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.drag.is_some() {
            return mouse::Interaction::Grabbing;
        }
        match cursor.position_in(bounds) {
            Some(position) if self.marker_at(position, bounds).is_some() => {
                mouse::Interaction::Pointer
            }
            Some(_) => mouse::Interaction::Grab,
            None => mouse::Interaction::default(),
        }
    }
}

impl TreeCanvas<'_> {
    fn publish_hover(
        &self,
        state: &mut CanvasState,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Option<Action<Message>> {
        let hovered = self.hovered_at(cursor, bounds);
        if hovered == state.hovered {
            return None;
        }
        state.hovered = hovered;
        Some(Action::publish(Message::Hover(hovered)))
    }

    fn draw_overview_name(
        &self,
        frame: &mut Frame,
        card: Rectangle,
        person: PersonId,
        colors: &TreeColors,
        zoom: f32,
    ) {
        let Some(texts) = self.labels.get(person) else {
            return;
        };
        frame.fill_text(Text {
            content: texts.overview_name.clone(),
            position: Point::new(card.x + metrics::TEXT_X * zoom, card.center_y()),
            max_width: f32::INFINITY,
            color: colors.text,
            size: Pixels(metrics::OVERVIEW_NAME_SIZE * zoom),
            font: BOLD,
            align_x: iced::advanced::text::Alignment::Left,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

/// The badges and check of a summary card.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct CardMarks {
    /// The person has data warnings.
    pub warning: bool,
    /// The person has suspected duplicates.
    pub duplicate: bool,
    /// The person's card is complete.
    pub complete: bool,
}

/// The warning and duplicate badges of a card, across its top edge on the
/// left, and the check of a complete card, across its bottom edge on the
/// left.
pub(super) fn draw_card_marks(
    frame: &mut Frame,
    card: Rectangle,
    marks: CardMarks,
    colors: &TreeColors,
    zoom: f32,
) {
    let size = metrics::BADGE * zoom;
    let mut x = card.x + metrics::PADDING * zoom;
    let y = card.y - size / 2.0;
    if marks.warning {
        draw_warning_badge(frame, Point::new(x, y), size, colors);
        x += size + 4.0 * zoom;
    }
    if marks.duplicate {
        draw_duplicate_badge(frame, Point::new(x, y), size, colors);
    }
    if marks.complete {
        let size = metrics::CHECK * zoom;
        let top_left = Point::new(
            card.x + metrics::PADDING * zoom,
            card.y + card.height - size / 2.0,
        );
        draw_complete_check(frame, top_left, size, colors);
    }
}

/// A line of text of a summary card.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CardLine<'a> {
    content: &'a str,
    /// The top of the line, in layout units from the top of the card.
    y: f32,
    size: f32,
    font: Font,
    /// Drawn in the muted colour rather than the text colour.
    muted: bool,
}

/// The lines of text of a summary card, from top to bottom: the last name
/// and the first names (on several lines when the card grew for them) in
/// `order`, the title of nobility when known, birth and death.
fn card_lines(texts: &CardText, order: NameOrder) -> Vec<CardLine<'_>> {
    let (first_line_y, second_line_y, birth_y, death_y) = if texts.title.is_some() {
        (
            metrics::TITLED_NAME_Y,
            metrics::TITLED_FIRST_NAMES_Y,
            metrics::TITLED_BIRTH_Y,
            metrics::TITLED_DEATH_Y,
        )
    } else {
        (
            metrics::NAME_Y,
            metrics::FIRST_NAMES_Y,
            metrics::BIRTH_Y,
            metrics::DEATH_Y,
        )
    };
    // The lines under the first names move down when they take several.
    let extra = texts.extra_height();
    let last_name = |y| CardLine {
        content: &texts.last_name,
        y,
        size: metrics::NAME_SIZE,
        font: BOLD,
        muted: false,
    };
    // First names in a smaller font stay centred on their line.
    let size = texts.first_names_size;
    let shrunk = (metrics::FIRST_NAMES_SIZE - size) * LINE_HEIGHT / 2.0;
    let first_names = |top: f32| {
        texts
            .first_names
            .iter()
            .enumerate()
            .map(move |(index, line)| CardLine {
                content: line,
                y: top + shrunk + index as f32 * metrics::FIRST_NAMES_LINE,
                size,
                font: Font::DEFAULT,
                muted: false,
            })
    };
    let mut lines = Vec::with_capacity(texts.first_names.len() + 4);
    match order {
        NameOrder::LastNameFirst => {
            lines.push(last_name(first_line_y));
            lines.extend(first_names(second_line_y));
        }
        NameOrder::FirstNamesFirst => {
            lines.extend(first_names(first_line_y));
            lines.push(last_name(second_line_y + extra));
        }
    }
    let muted = |content, y, size| CardLine {
        content,
        y,
        size,
        font: Font::DEFAULT,
        muted: true,
    };
    if let Some(title) = &texts.title {
        lines.push(muted(title, metrics::TITLE_Y + extra, metrics::TITLE_SIZE));
    }
    lines.push(muted(&texts.birth, birth_y + extra, metrics::DATE_SIZE));
    lines.push(muted(&texts.death, death_y + extra, metrics::DATE_SIZE));
    lines
}

/// Draws the texts of a summary card ([`card_lines`]).
pub(super) fn draw_card_texts(
    frame: &mut Frame,
    card: Rectangle,
    texts: &CardText,
    order: NameOrder,
    colors: &TreeColors,
    zoom: f32,
) {
    let x = card.x + metrics::TEXT_X * zoom;
    for line in card_lines(texts, order) {
        frame.fill_text(Text {
            content: line.content.to_owned(),
            position: Point::new(x, card.y + line.y * zoom),
            max_width: f32::INFINITY,
            color: if line.muted {
                colors.muted
            } else {
                colors.text
            },
            size: Pixels(line.size * zoom),
            font: line.font,
            align_x: iced::advanced::text::Alignment::Left,
            align_y: alignment::Vertical::Top,
            ..Text::default()
        });
    }
}

pub(super) struct CardStyle<'a> {
    pub colors: &'a TreeColors,
    pub sex: Sex,
    pub selected: bool,
    pub hovered: bool,
    pub zoom: f32,
}

/// Far away: a block in the sex colour, ringed when selected.
fn draw_block(frame: &mut Frame, card: Rectangle, style: &CardStyle<'_>) {
    if style.selected {
        let ring = 6.0 * style.zoom.max(0.5);
        frame.fill_rectangle(
            Point::new(card.x - ring, card.y - ring),
            Size::new(card.width + 2.0 * ring, card.height + 2.0 * ring),
            style.colors.selected,
        );
    }
    frame.fill_rectangle(card.position(), card.size(), style.colors.sex(style.sex));
}

pub(super) fn draw_card_body(
    frame: &mut Frame,
    card: Rectangle,
    style: &CardStyle<'_>,
    pictures: &Pictures,
    picture: Option<&image::Handle>,
) {
    let zoom = style.zoom;
    let colors = style.colors;
    let radius = metrics::RADIUS * zoom;
    if style.selected {
        let gap = 5.0 * zoom;
        let ring = Path::rounded_rectangle(
            Point::new(card.x - gap, card.y - gap),
            Size::new(card.width + 2.0 * gap, card.height + 2.0 * gap),
            (radius + gap).into(),
        );
        frame.stroke(
            &ring,
            Stroke::default()
                .with_color(colors.selected)
                .with_width(3.0 * zoom),
        );
    }
    let shadow = Path::rounded_rectangle(
        Point::new(card.x, card.y + 3.0 * zoom),
        card.size(),
        radius.into(),
    );
    frame.fill(&shadow, colors.shadow);
    let body = Path::rounded_rectangle(card.position(), card.size(), radius.into());
    frame.fill(&body, colors.card);
    let (border_color, border_width) = if style.hovered {
        (colors.hovered, metrics::BORDER_HOVERED)
    } else {
        (colors.sex(style.sex), metrics::BORDER)
    };
    frame.stroke(
        &body,
        Stroke::default()
            .with_color(border_color)
            .with_width(border_width * zoom),
    );

    let picture_area = Rectangle::new(
        Point::new(
            card.x + metrics::PADDING * zoom,
            card.y + (metrics::CARD_HEIGHT - metrics::PICTURE) / 2.0 * zoom,
        ),
        Size::new(metrics::PICTURE * zoom, metrics::PICTURE * zoom),
    );
    if let Some(handle) = picture {
        frame.draw_image(
            picture_area,
            iced::advanced::image::Image::new(handle.clone()),
        );
        return;
    }
    frame.fill(
        &Path::rounded_rectangle(
            picture_area.position(),
            picture_area.size(),
            (8.0 * zoom).into(),
        ),
        theme::picture_background(colors, style.sex),
    );
    let inset = 6.0 * zoom;
    let picture = picture_area;
    frame.draw_svg(
        Rectangle::new(
            Point::new(picture.x + inset, picture.y + inset),
            Size::new(picture.width - 2.0 * inset, picture.height - 2.0 * inset),
        ),
        iced::advanced::svg::Svg::new(pictures.default_for(style.sex).clone())
            .color(colors.sex(style.sex)),
    );
}

/// An orange circle with an exclamation mark: the person has data warnings.
pub(super) fn draw_warning_badge(
    frame: &mut Frame,
    top_left: Point,
    size: f32,
    colors: &TreeColors,
) {
    let center = Point::new(top_left.x + size / 2.0, top_left.y + size / 2.0);
    frame.fill(&Path::circle(center, size / 2.0), colors.repeated);
    let mark = colors.on_repeated;
    let width = size * 0.14;
    frame.fill(
        &Path::rounded_rectangle(
            Point::new(center.x - width / 2.0, top_left.y + size * 0.2),
            Size::new(width, size * 0.38),
            (width / 2.0).into(),
        ),
        mark,
    );
    frame.fill(
        &Path::circle(Point::new(center.x, top_left.y + size * 0.76), width * 0.65),
        mark,
    );
}

/// A small green circle with a check mark: the person's card is complete.
pub(super) fn draw_complete_check(
    frame: &mut Frame,
    top_left: Point,
    size: f32,
    colors: &TreeColors,
) {
    let center = Point::new(top_left.x + size / 2.0, top_left.y + size / 2.0);
    frame.fill(&Path::circle(center, size / 2.0), colors.complete);
    let stroke = Stroke::default()
        .with_color(colors.on_complete)
        .with_width((size * 0.14).max(1.0))
        .with_line_cap(iced::widget::canvas::LineCap::Round)
        .with_line_join(iced::widget::canvas::LineJoin::Round);
    let mark = Path::new(|builder| {
        builder.move_to(Point::new(
            top_left.x + size * 0.28,
            top_left.y + size * 0.52,
        ));
        builder.line_to(Point::new(
            top_left.x + size * 0.44,
            top_left.y + size * 0.68,
        ));
        builder.line_to(Point::new(
            top_left.x + size * 0.73,
            top_left.y + size * 0.36,
        ));
    });
    frame.stroke(&mark, stroke);
}

/// An orange circle with two overlapping cards: the person has suspected
/// duplicates.
pub(super) fn draw_duplicate_badge(
    frame: &mut Frame,
    top_left: Point,
    size: f32,
    colors: &TreeColors,
) {
    let center = Point::new(top_left.x + size / 2.0, top_left.y + size / 2.0);
    frame.fill(&Path::circle(center, size / 2.0), colors.repeated);
    let stroke = Stroke::default()
        .with_color(colors.on_repeated)
        .with_width((size * 0.09).max(1.0));
    let side = size * 0.36;
    let offset = size * 0.12;
    for shift in [-offset, offset] {
        frame.stroke(
            &Path::rounded_rectangle(
                Point::new(center.x - side / 2.0 + shift, center.y - side / 2.0 + shift),
                Size::new(side, side),
                (side * 0.2).into(),
            ),
            stroke,
        );
    }
}

/// Estimated width of a pill label: pills are centred, so a rough estimate
/// with some padding is enough and avoids measuring text on every frame.
fn pill_width(label: &str, size: f32) -> f32 {
    label.chars().count() as f32 * size * 0.62 + size * 1.4
}

/// The Sosa number, in a pill across the top edge of the card, on the right.
fn draw_sosa(frame: &mut Frame, card: Rectangle, label: &str, style: &CardStyle<'_>) {
    let zoom = style.zoom;
    let size = metrics::PILL_TEXT * zoom;
    let height = metrics::PILL_HEIGHT * zoom;
    let width = pill_width(label, size);
    let pill = Rectangle::new(
        Point::new(
            card.x + card.width - metrics::PADDING * zoom - width,
            card.y - height / 2.0,
        ),
        Size::new(width, height),
    );
    draw_pill(
        frame,
        pill,
        label,
        style.colors.badge(style.sex),
        style.colors.on_badge,
        size,
    );
}

fn draw_marker(frame: &mut Frame, marker: Rect, label: &str, colors: &TreeColors, zoom: f32) {
    let pill = Rectangle::new(
        Point::new(marker.x, marker.y),
        Size::new(marker.width, marker.height),
    );
    draw_pill(
        frame,
        pill,
        label,
        colors.repeated,
        colors.on_repeated,
        metrics::PILL_TEXT * zoom,
    );
}

pub(super) fn draw_pill(
    frame: &mut Frame,
    pill: Rectangle,
    label: &str,
    background: Color,
    text: Color,
    size: f32,
) {
    frame.fill(
        &Path::rounded_rectangle(pill.position(), pill.size(), (pill.height / 2.0).into()),
        background,
    );
    frame.fill_text(Text {
        content: label.to_owned(),
        position: pill.center(),
        max_width: f32::INFINITY,
        color: text,
        size: Pixels(size),
        font: BOLD,
        align_x: iced::advanced::text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pills_grow_with_their_label() {
        assert!(pill_width("Sosa 1024", 11.0) > pill_width("Sosa 2", 11.0));
        let marker = repeated_marker(Rect::new(0.0, 0.0, 248.0, 104.0));
        assert_eq!(marker.bottom() - marker.height / 2.0, 104.0);
        assert!(marker.right() < 248.0);
    }

    fn texts(first_names: &[&str], title: Option<&str>) -> CardText {
        CardText {
            last_name: "Kervella".into(),
            overview_name: "Kervella".into(),
            first_names: first_names.iter().map(|&name| name.to_owned()).collect(),
            first_names_size: metrics::FIRST_NAMES_SIZE,
            title: title.map(str::to_owned),
            birth: "b. 1850".into(),
            death: "d. 1910".into(),
            picture: None,
        }
    }

    #[test]
    fn the_names_are_drawn_in_the_chosen_order() {
        for title in [None, Some("Comte")] {
            for first_names in [&["Odon"][..], &["Odon Jakez", "Loeiz"]] {
                let texts = texts(first_names, title);
                let contents = |order| -> Vec<&str> {
                    card_lines(&texts, order)
                        .iter()
                        .map(|line| line.content)
                        .collect()
                };
                let names = first_names.len() + 1;
                let last_first = contents(NameOrder::LastNameFirst);
                assert_eq!(last_first[0], "Kervella");
                assert_eq!(last_first[1..names], *first_names);
                let first_first = contents(NameOrder::FirstNamesFirst);
                assert_eq!(first_first[..names - 1], *first_names);
                assert_eq!(first_first[names - 1], "Kervella");
                // The lines under the names stay where they were.
                let rest = |order| card_lines(&texts, order).split_off(names);
                assert_eq!(
                    rest(NameOrder::LastNameFirst),
                    rest(NameOrder::FirstNamesFirst)
                );
            }
        }
    }

    #[test]
    fn the_lines_of_a_card_never_overlap() {
        for order in NameOrder::ALL {
            for title in [None, Some("Comte")] {
                for first_names in [&["Odon"][..], &["Odon Jakez", "Loeiz", "Tugdual"]] {
                    let texts = texts(first_names, title);
                    let lines = card_lines(&texts, order);
                    for pair in lines.windows(2) {
                        assert!(
                            pair[1].y >= pair[0].y + pair[0].size,
                            "{order:?}, {title:?}: {:?} then {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                    let last = lines.last().unwrap();
                    let height = metrics::CARD_HEIGHT + texts.extra_height();
                    assert!(last.y + last.size * LINE_HEIGHT <= height, "{last:?}");
                }
            }
        }
    }
}
