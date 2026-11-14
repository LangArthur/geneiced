//! Moves a value that cannot be cloned through an iced message.

use std::fmt;
use std::sync::{Arc, Mutex};

/// iced messages must be `Clone`; this wrapper shares one slot between the
/// clones, and the first [`Handoff::take`] gets the value.
pub struct Handoff<T>(Arc<Mutex<Option<T>>>);

impl<T> Handoff<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    pub fn take(&self) -> Option<T> {
        match self.0.lock() {
            Ok(mut slot) => slot.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        }
    }
}

impl<T> Clone for Handoff<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> fmt::Debug for Handoff<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Handoff(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_is_taken_once_across_clones() {
        let handoff = Handoff::new(String::from("tree"));
        let clone = handoff.clone();
        assert_eq!(clone.take().as_deref(), Some("tree"));
        assert_eq!(handoff.take(), None);
    }
}
