//! Layout of the timeline: the events of a tree that have an exact date, in
//! chronological order, stacked in rows so that they never overlap.
//!
//! Time runs along the horizontal axis. Every event is drawn as an item of
//! the same width in pixels, starting at its date: the stacking depends on
//! the time scale only (pixels per day), never on where the timeline is
//! scrolled, so it can be computed once per zoom level. A stacking computed
//! at some scale never overlaps at a larger scale, since zooming in only
//! moves items apart.
//!
//! - [`camera`]: the part of the timeline shown in a viewport, and smooth
//!   moves;
//! - [`axis`]: the ticks of the time axis.

pub mod axis;
pub mod camera;

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::ops::Range;

use geneiced_core::{Event, EventId, EventKind, FamilyTree};

/// An event placed on the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineEntry {
    pub event: EventId,
    /// Day number of the event's date (see
    /// [`PartialDate::day_number`](geneiced_core::PartialDate::day_number)).
    pub day: i64,
}

/// The events of the timeline, in chronological order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimelineLayout {
    entries: Vec<TimelineEntry>,
}

impl TimelineLayout {
    /// The events of `tree` that have an exact date and a type accepted by
    /// `shown`. Events of the same day are ordered by type (built-in types
    /// first, in life order), then by identifier.
    /// The events of `tree` that `shown` accepts and that have an exact
    /// date, in order.
    pub fn build(tree: &FamilyTree, shown: impl Fn(&Event) -> bool) -> Self {
        let mut entries: Vec<(TimelineEntry, EventKind)> = tree
            .events()
            .filter(|event| shown(event))
            .filter_map(|event| {
                let day = event.date.as_exact()?.day_number();
                Some((
                    TimelineEntry {
                        event: event.id,
                        day,
                    },
                    event.kind,
                ))
            })
            .collect();
        entries.sort_unstable_by_key(|(entry, kind)| (entry.day, *kind, entry.event));
        Self {
            entries: entries.into_iter().map(|(entry, _)| entry).collect(),
        }
    }

    pub fn entries(&self) -> &[TimelineEntry] {
        &self.entries
    }

    pub fn entry(&self, index: usize) -> Option<&TimelineEntry> {
        self.entries.get(index)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Day numbers of the first and last events.
    pub fn span(&self) -> Option<(i64, i64)> {
        Some((self.entries.first()?.day, self.entries.last()?.day))
    }

    /// Indices of the entries dated from `first` to `last` (both included).
    pub fn between(&self, first: f64, last: f64) -> Range<usize> {
        let start = self
            .entries
            .partition_point(|entry| (entry.day as f64) < first);
        let end = self
            .entries
            .partition_point(|entry| (entry.day as f64) <= last);
        start..end.max(start)
    }

    /// Stacks the entries in rows at `pixels_per_day`, each entry taking
    /// `footprint` pixels (its width and the gap after it): in a row, an
    /// entry starts at least `footprint` pixels after the previous one. Each
    /// entry goes to the lowest row free at its date.
    pub fn stack(&self, pixels_per_day: f64, footprint: f32) -> Stacking {
        // Days an entry keeps its row busy. Dates are whole days, so the next
        // entry of the row may start that many days later.
        let busy_days = if pixels_per_day > 0.0 {
            (f64::from(footprint.max(0.0)) / pixels_per_day)
                .ceil()
                .min(1e15) as i64
        } else {
            i64::MAX / 2
        };
        let mut rows = Vec::with_capacity(self.entries.len());
        // Every entry keeps its row busy for the same time, and entries come
        // in chronological order: rows become free in the order they were
        // taken.
        let mut busy: VecDeque<(i64, u32)> = VecDeque::new();
        let mut free: BinaryHeap<Reverse<u32>> = BinaryHeap::new();
        let mut row_count = 0u32;
        for entry in &self.entries {
            while let Some(&(free_from, row)) = busy.front() {
                if free_from > entry.day {
                    break;
                }
                busy.pop_front();
                free.push(Reverse(row));
            }
            let row = match free.pop() {
                Some(Reverse(row)) => row,
                None => {
                    row_count += 1;
                    row_count - 1
                }
            };
            busy.push_back((entry.day.saturating_add(busy_days), row));
            rows.push(row);
        }
        Stacking { rows, row_count }
    }
}

/// The row of every entry of a [`TimelineLayout`] at one time scale, row 0
/// being the closest to the axis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stacking {
    rows: Vec<u32>,
    row_count: u32,
}

impl Stacking {
    /// Row of the entry at `index` of the layout.
    pub fn row(&self, index: usize) -> Option<u32> {
        self.rows.get(index).copied()
    }

    pub fn row_count(&self) -> u32 {
        self.row_count
    }
}

#[cfg(test)]
mod tests;
