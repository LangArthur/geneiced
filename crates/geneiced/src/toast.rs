//! Short, non-blocking notifications that disappear on their own.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

impl ToastKind {
    fn lifetime(self) -> Duration {
        match self {
            ToastKind::Info => Duration::from_secs(4),
            ToastKind::Error => Duration::from_secs(8),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
    expires_at: Instant,
}

/// The notifications currently shown, oldest first.
#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next_id: u64,
}

impl Toasts {
    /// At most this many notifications are shown; older ones are dropped.
    const MAX_VISIBLE: usize = 4;

    pub fn push(&mut self, kind: ToastKind, text: String, now: Instant) {
        if self.items.len() == Self::MAX_VISIBLE {
            self.items.remove(0);
        }
        self.items.push(Toast {
            id: self.next_id,
            kind,
            text,
            expires_at: now + kind.lifetime(),
        });
        self.next_id += 1;
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|toast| toast.id != id);
    }

    /// Drops expired notifications.
    pub fn expire(&mut self, now: Instant) {
        self.items.retain(|toast| toast.expires_at > now);
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Toast> {
        self.items.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_expire_after_their_lifetime() {
        let start = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "saved".into(), start);
        toasts.push(ToastKind::Error, "failed".into(), start);
        toasts.expire(start + Duration::from_secs(5));
        let texts: Vec<_> = toasts.iter().map(|toast| toast.text.as_str()).collect();
        assert_eq!(texts, ["failed"]);
        toasts.expire(start + Duration::from_secs(9));
        assert!(toasts.is_empty());
    }

    #[test]
    fn only_the_latest_notifications_are_kept() {
        let now = Instant::now();
        let mut toasts = Toasts::default();
        for index in 0..6 {
            toasts.push(ToastKind::Info, index.to_string(), now);
        }
        let texts: Vec<_> = toasts.iter().map(|toast| toast.text.as_str()).collect();
        assert_eq!(texts, ["2", "3", "4", "5"]);
    }

    #[test]
    fn notifications_can_be_dismissed() {
        let now = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "a".into(), now);
        toasts.push(ToastKind::Info, "b".into(), now);
        let first = toasts.iter().next().map(|toast| toast.id).unwrap();
        toasts.dismiss(first);
        assert_eq!(toasts.iter().count(), 1);
        assert_eq!(toasts.iter().next().map(|t| t.text.as_str()), Some("b"));
    }
}
