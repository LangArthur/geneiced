//! The current day, for the figures that depend on it (who may still be
//! alive), and the current time, for when a note was created.

/// Today's day number (days since 1970-01-01, in UTC).
pub fn current_day() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs() / 86_400).unwrap_or(i64::MAX)
        })
}

/// The current time, in seconds since 1970-01-01 UTC.
pub fn current_time() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_is_after_the_code_was_written() {
        // 28 November 2026.
        assert!(current_day() >= 20_785);
        assert!(current_time() >= 20_785 * 86_400);
    }
}
