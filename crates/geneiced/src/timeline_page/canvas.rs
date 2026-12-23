//! Drawing of the timeline, and the pointer interactions on it.
//!
//! Only the items in view are drawn. The axis band is drawn last, over the
//! rows scrolled below it, with a mark for every event in view and the
//! ticks of the time scale.

use std::collections::HashMap;

use geneiced_core::{Date, EventId, FamilyTree, Sex};
use geneiced_i18n::Localizer;
use geneiced_layout::timeline::axis::ticks;
use geneiced_layout::{Stacking, TickSpacing, TimeCamera, TimelineLayout};
use iced::border::Radius;
use iced::widget::canvas::path::Arc;
use iced::widget::canvas::{Action, Event, Frame, Geometry, Path, Program, Stroke, Text};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme, alignment, mouse, window};

use super::{Detail, Message, Placement, metrics};
use crate::click::PendingClick;
use crate::theme::{self, TreeColors};

/// Zoom factor of one wheel notch.
const WHEEL_STEP: f32 = 1.25;
/// Pixels of a high-precision scroll counted as one notch.
const PIXELS_PER_NOTCH: f32 = 50.0;
/// Minimum distance between ticks, by the length of their labels.
const TICK_SPACING: TickSpacing = TickSpacing {
    day: 150.0,
    month: 130.0,
    year: 70.0,
};

/// The timeline drawn on a canvas.
#[derive(Debug)]
pub struct TimelineCanvas<'a> {
    pub layout: &'a TimelineLayout,
    pub stacking: &'a Stacking,
    pub detail: Detail,
    pub tree: &'a FamilyTree,
    pub camera: TimeCamera,
    pub labels: &'a HashMap<EventId, String>,
    pub localizer: &'a Localizer,
    pub hovered: Option<usize>,
    /// Changes whenever the layout is rebuilt, so that entry indices kept by
    /// the canvas are forgotten.
    pub revision: u64,
}

#[derive(Debug, Default)]
pub struct CanvasState {
    size: Option<Size>,
    revision: u64,
    hovered: Option<usize>,
    /// Last pointer position while the timeline is dragged.
    drag: Option<Point>,
    /// A press on an event that opens its card if it is a click.
    click: Option<PendingClick<usize>>,
}

impl TimelineCanvas<'_> {
    fn placement(&self, bounds: Rectangle) -> Placement {
        Placement {
            camera: self.camera,
            viewport: bounds.size(),
            detail: self.detail,
        }
    }

    /// The entry under a position of the viewport.
    fn entry_at(&self, position: Point, bounds: Rectangle) -> Option<usize> {
        let placement = self.placement(bounds);
        if position.y >= placement.axis_y() {
            return None;
        }
        let first = self
            .camera
            .day_at(position.x - self.detail.width(), bounds.width);
        let last = self.camera.day_at(position.x, bounds.width);
        let rows = placement.rows();
        self.layout.between(first, last).find(|index| {
            match (self.layout.entry(*index), self.stacking.row(*index)) {
                (Some(entry), Some(row)) => {
                    rows.contains(&row) && placement.item(entry.day, row).contains(position)
                }
                _ => false,
            }
        })
    }

    fn publish_hover(
        &self,
        state: &mut CanvasState,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Option<Action<Message>> {
        let hovered = cursor
            .position_in(bounds)
            .and_then(|position| self.entry_at(position, bounds));
        if hovered == state.hovered {
            return None;
        }
        state.hovered = hovered;
        Some(Action::publish(Message::Hover(hovered)))
    }

    /// Sex colours of the persons of an event: the first one, and the
    /// second one when several persons take part.
    fn colors_of(&self, event: EventId, colors: &TreeColors) -> (Color, Option<Color>) {
        let sex = |person| {
            self.tree
                .person(person)
                .map_or(Sex::Unknown, |person| person.sex)
        };
        match self
            .tree
            .event(event)
            .map(|event| event.participants.as_slice())
        {
            Some([first, second, ..]) => (colors.sex(sex(*first)), Some(colors.sex(sex(*second)))),
            Some([only]) => (colors.sex(sex(*only)), None),
            _ => (colors.sex(Sex::Unknown), None),
        }
    }
}

impl Program<Message> for TimelineCanvas<'_> {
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
            state.click = None;
        }
        // Checked on window events only, so that no pointer event is lost.
        if matches!(event, Event::Window(_)) && state.size != Some(bounds.size()) {
            state.size = Some(bounds.size());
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
                state.drag = cursor.position();
                state.click = state
                    .drag
                    .zip(self.entry_at(position, bounds))
                    .map(|(origin, index)| PendingClick::new(origin, index));
                Some(Action::publish(Message::Pressed).and_capture())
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
                let notches = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / PIXELS_PER_NOTCH,
                };
                if notches == 0.0 {
                    return None;
                }
                Some(
                    Action::publish(Message::Zoom {
                        factor: WHEEL_STEP.powf(notches),
                        anchor: position.x - bounds.width / 2.0,
                    })
                    .and_capture(),
                )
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

        let placement = self.placement(bounds);
        let columns = placement.columns(self.layout);
        let rows = placement.rows();
        for index in columns.clone() {
            let (Some(entry), Some(row)) = (self.layout.entry(index), self.stacking.row(index))
            else {
                continue;
            };
            if !rows.contains(&row) {
                continue;
            }
            let item = placement.item(entry.day, row);
            let accent = self.colors_of(entry.event, &colors);
            let hovered = self.hovered == Some(index);
            match self.detail {
                Detail::Chips => {
                    let label = self.labels.get(&entry.event).map(String::as_str);
                    draw_chip(&mut frame, item, label, accent, hovered, &colors);
                }
                Detail::Dots => draw_dot(&mut frame, item, accent, hovered, &colors),
            }
        }

        self.draw_axis(&mut frame, &placement, columns, &colors);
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
            Some(_) => mouse::Interaction::Grab,
            None => mouse::Interaction::default(),
        }
    }
}

impl TimelineCanvas<'_> {
    /// The axis band: its line, a mark for every event in view, and the
    /// ticks of the time scale with their dates.
    fn draw_axis(
        &self,
        frame: &mut Frame,
        placement: &Placement,
        columns: std::ops::Range<usize>,
        colors: &TreeColors,
    ) {
        let width = placement.viewport.width;
        let axis_y = placement.axis_y();
        frame.fill_rectangle(
            Point::new(0.0, axis_y),
            Size::new(width, metrics::AXIS_HEIGHT),
            colors.canvas,
        );
        frame.fill_rectangle(Point::new(0.0, axis_y), Size::new(width, 2.0), colors.line);

        // One mark per pixel column at most: entries are in date order.
        let mut last_column = None;
        for index in columns {
            let Some(entry) = self.layout.entry(index) else {
                continue;
            };
            let x = self.camera.x_of(entry.day as f64, width).round();
            if last_column == Some(x) || !(0.0..=width).contains(&x) {
                continue;
            }
            last_column = Some(x);
            frame.fill_rectangle(
                Point::new(x, axis_y + 2.0),
                Size::new(1.0, 4.0),
                colors.muted,
            );
        }

        let first = self.camera.day_at(0.0, width);
        let last = self.camera.day_at(width, width);
        for tick in ticks(first, last, self.camera.pixels_per_day(), TICK_SPACING) {
            let x = self.camera.x_of(tick.day as f64, width);
            frame.fill_rectangle(
                Point::new(x - 0.5, axis_y),
                Size::new(1.0, metrics::TICK_LENGTH + 2.0),
                colors.line,
            );
            frame.fill_text(Text {
                content: self.localizer.date(&Date::On(tick.date)),
                position: Point::new(x, axis_y + metrics::TICK_LENGTH + 6.0),
                max_width: f32::INFINITY,
                color: colors.muted,
                size: Pixels(metrics::TICK_TEXT),
                align_x: iced::advanced::text::Alignment::Center,
                align_y: alignment::Vertical::Top,
                ..Text::default()
            });
        }
    }
}

/// A chip: the event's label, with a bar in the sex colour of each person
/// on its left.
fn draw_chip(
    frame: &mut Frame,
    item: Rectangle,
    label: Option<&str>,
    (first, second): (Color, Option<Color>),
    hovered: bool,
    colors: &TreeColors,
) {
    let radius = metrics::CHIP_RADIUS;
    let body = Path::rounded_rectangle(item.position(), item.size(), radius.into());
    frame.fill(&body, colors.card);

    let accent = |frame: &mut Frame, y: f32, height: f32, radius: Radius, color: Color| {
        frame.fill(
            &Path::rounded_rectangle(
                Point::new(item.x, y),
                Size::new(metrics::ACCENT_WIDTH, height),
                radius,
            ),
            color,
        );
    };
    let left = |top: f32, bottom: f32| Radius {
        top_left: top,
        top_right: 0.0,
        bottom_right: 0.0,
        bottom_left: bottom,
    };
    match second {
        None => accent(frame, item.y, item.height, left(radius, radius), first),
        Some(second) => {
            let half = item.height / 2.0;
            accent(frame, item.y, half, left(radius, 0.0), first);
            accent(frame, item.y + half, half, left(0.0, radius), second);
        }
    }

    let (border, width) = if hovered {
        (colors.hovered, 2.0)
    } else {
        (colors.line, 1.0)
    };
    frame.stroke(
        &body,
        Stroke::default().with_color(border).with_width(width),
    );

    if let Some(label) = label {
        frame.fill_text(Text {
            content: label.to_owned(),
            position: Point::new(item.x + metrics::CHIP_TEXT_X, item.center_y()),
            max_width: f32::INFINITY,
            color: colors.text,
            size: Pixels(metrics::CHIP_TEXT),
            align_x: iced::advanced::text::Alignment::Left,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

/// A dot in the sex colour, split in two for a couple.
fn draw_dot(
    frame: &mut Frame,
    item: Rectangle,
    (first, second): (Color, Option<Color>),
    hovered: bool,
    colors: &TreeColors,
) {
    let center = item.center();
    let radius = item.width / 2.0;
    frame.fill(&Path::circle(center, radius), first);
    if let Some(second) = second {
        // The right half, for the second partner.
        let half = Path::new(|builder| {
            builder.move_to(center);
            builder.arc(Arc {
                center,
                radius,
                start_angle: iced::Radians(-std::f32::consts::FRAC_PI_2),
                end_angle: iced::Radians(std::f32::consts::FRAC_PI_2),
            });
            builder.close();
        });
        frame.fill(&half, second);
    }
    if hovered {
        frame.stroke(
            &Path::circle(center, radius + 2.0),
            Stroke::default().with_color(colors.hovered).with_width(2.0),
        );
    }
}
