//! Ticks of the time axis: dates at a regular step, chosen so that ticks
//! are as close as their labels allow. Steps are whole days, months or
//! years, aligned on the calendar (the 1st of the month, January, years
//! that are multiples of the step).

use geneiced_core::PartialDate;
use geneiced_core::date::{civil_from_days, days_from_civil, days_in_month};

/// Minimum distance between two ticks, in pixels, by the precision of their
/// labels: a day label ("14 March 1850") is longer than a year label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickSpacing {
    pub day: f32,
    pub month: f32,
    pub year: f32,
}

/// Time between two ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Days of the month 1, 1 + n, 1 + 2n... at least n days before the
    /// 1st of the next month.
    Days(u8),
    /// Months 1, 1 + n, 1 + 2n...
    Months(u8),
    /// Years that are multiples of n.
    Years(u32),
}

const STEPS: [Step; 20] = [
    Step::Days(1),
    Step::Days(2),
    Step::Days(5),
    Step::Days(10),
    Step::Months(1),
    Step::Months(2),
    Step::Months(3),
    Step::Months(6),
    Step::Years(1),
    Step::Years(2),
    Step::Years(5),
    Step::Years(10),
    Step::Years(20),
    Step::Years(50),
    Step::Years(100),
    Step::Years(200),
    Step::Years(500),
    Step::Years(1000),
    Step::Years(2000),
    Step::Years(5000),
];

/// Upper bound on the ticks returned, whatever the arguments.
const MAX_TICKS: usize = 2000;

impl Step {
    /// Shortest time between two consecutive ticks, in days.
    fn min_days(self) -> f64 {
        match self {
            Step::Days(n) => f64::from(n),
            // From February, the shortest months.
            Step::Months(1) => 28.0,
            Step::Months(2) => 59.0,
            Step::Months(3) => 89.0,
            Step::Months(n) => f64::from(n) * 30.0,
            Step::Years(n) => f64::from(n) * 365.0,
        }
    }

    fn spacing(self, spacing: TickSpacing) -> f32 {
        match self {
            Step::Days(_) => spacing.day,
            Step::Months(_) => spacing.month,
            Step::Years(_) => spacing.year,
        }
    }

    /// The shortest step whose ticks are at least the spacing of their
    /// labels apart at `pixels_per_day`; the longest step when none is.
    pub fn choose(pixels_per_day: f64, spacing: TickSpacing) -> Step {
        STEPS
            .into_iter()
            .find(|step| step.min_days() * pixels_per_day >= f64::from(step.spacing(spacing)))
            .unwrap_or(Step::Years(5000))
    }
}

/// A tick: a date whose precision matches the step (a day, a month or a
/// year), and its day number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    pub day: i64,
    pub date: PartialDate,
}

/// The ticks between the days `first` and `last` (both included) at
/// `pixels_per_day`, in chronological order. Dates outside the supported
/// years get no tick.
pub fn ticks(first: f64, last: f64, pixels_per_day: f64, spacing: TickSpacing) -> Vec<Tick> {
    let min_day = days_from_civil(PartialDate::MIN_YEAR, 1, 1);
    let max_day = days_from_civil(PartialDate::MAX_YEAR, 12, 31);
    if !first.is_finite() || !last.is_finite() {
        return Vec::new();
    }
    let first = (first.ceil() as i64).max(min_day);
    let last = (last.floor() as i64).min(max_day);
    if first > last {
        return Vec::new();
    }
    let (start_year, start_month, _) = civil_from_days(first);
    // Within the supported years by the clamping above.
    let start_year = start_year as i32;
    let mut ticks = Vec::new();
    let mut push = |date: Result<PartialDate, _>| -> bool {
        let Ok(date) = date else {
            return true;
        };
        let day = date.day_number();
        if day > last || ticks.len() >= MAX_TICKS {
            return false;
        }
        if day >= first {
            ticks.push(Tick { day, date });
        }
        true
    };
    match Step::choose(pixels_per_day, spacing) {
        Step::Days(step) => {
            let (mut year, mut month) = (start_year, start_month);
            'months: while year <= PartialDate::MAX_YEAR {
                let length = days_in_month(year, month);
                let mut day = 1u8;
                while day.saturating_add(step) <= length.saturating_add(1) {
                    if !push(PartialDate::exact(year, month, day)) {
                        break 'months;
                    }
                    day = day.saturating_add(step);
                }
                (year, month) = next_month(year, month);
            }
        }
        Step::Months(step) => {
            let mut year = start_year;
            'years: while year <= PartialDate::MAX_YEAR {
                for month in (1..=12).step_by(usize::from(step.max(1))) {
                    if !push(PartialDate::month_year(year, month)) {
                        break 'years;
                    }
                }
                year += 1;
            }
        }
        Step::Years(step) => {
            let step = i32::try_from(step.max(1)).unwrap_or(i32::MAX);
            let mut year = start_year.div_euclid(step) * step;
            if year < PartialDate::MIN_YEAR {
                year += step;
            }
            while year <= PartialDate::MAX_YEAR {
                if !push(PartialDate::year_only(year)) {
                    break;
                }
                year = year.saturating_add(step);
            }
        }
    }
    ticks
}

fn next_month(year: i32, month: u8) -> (i32, u8) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}
