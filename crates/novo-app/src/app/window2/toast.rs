//! Toast policy: at most one toast visible; the others collapse into a counter
//! in the status bar. Errors stay until dismissed; info fades.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Kind {
    Info,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct Toast {
    pub kind: Kind,
    pub text: String,
    /// Seconds on screen so far.
    pub age: f32,
}

/// How long an info toast stays.
pub(in crate::app) const INFO_SECONDS: f32 = 4.0;

#[derive(Debug, Default)]
pub(in crate::app) struct ToastQueue {
    shown: Option<Toast>,
    waiting: VecDeque<Toast>,
}

impl ToastQueue {
    /// Add a toast. A repeat of the visible or last waiting text is dropped.
    /// An error jumps the queue: it replaces a visible info toast, which goes
    /// back to waiting.
    pub(in crate::app) fn push(&mut self, kind: Kind, text: impl Into<String>) {
        let text = text.into();
        let same = |t: &Toast| t.kind == kind && t.text == text;
        if self.shown.as_ref().is_some_and(same) || self.waiting.back().is_some_and(same) {
            return;
        }
        let toast = Toast {
            kind,
            text,
            age: 0.0,
        };
        match (&self.shown, kind) {
            (None, _) => self.shown = Some(toast),
            (Some(s), Kind::Error) if s.kind == Kind::Info => {
                let old = self.shown.replace(toast);
                if let Some(mut o) = old {
                    o.age = 0.0;
                    self.waiting.push_front(o);
                }
            }
            _ => self.waiting.push_back(toast),
        }
    }

    /// Advance time; an info toast whose time is up gives way to the next.
    pub(in crate::app) fn tick(&mut self, dt: f32) {
        if let Some(s) = &mut self.shown {
            s.age += dt;
            if s.kind == Kind::Info && s.age >= INFO_SECONDS {
                self.shown = self.waiting.pop_front();
            }
        }
    }

    /// The person closed the visible toast.
    pub(in crate::app) fn dismiss(&mut self) {
        self.shown = self.waiting.pop_front();
    }

    pub(in crate::app) fn visible(&self) -> Option<&Toast> {
        self.shown.as_ref()
    }

    /// The counter for the status bar: how many are waiting behind the visible one.
    pub(in crate::app) fn collapsed(&self) -> usize {
        self.waiting.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_is_visible_the_rest_count() {
        let mut q = ToastQueue::default();
        q.push(Kind::Info, "a");
        q.push(Kind::Info, "b");
        q.push(Kind::Info, "c");
        assert_eq!(q.visible().unwrap().text, "a");
        assert_eq!(q.collapsed(), 2);
    }

    #[test]
    fn info_fades_and_next_shows() {
        let mut q = ToastQueue::default();
        q.push(Kind::Info, "a");
        q.push(Kind::Info, "b");
        q.tick(INFO_SECONDS + 0.1);
        assert_eq!(q.visible().unwrap().text, "b");
        assert_eq!(q.collapsed(), 0);
        q.tick(INFO_SECONDS + 0.1);
        assert!(q.visible().is_none());
    }

    #[test]
    fn errors_stay_until_dismissed() {
        let mut q = ToastQueue::default();
        q.push(Kind::Error, "boom");
        q.tick(100.0);
        assert_eq!(q.visible().unwrap().text, "boom");
        q.dismiss();
        assert!(q.visible().is_none());
    }

    #[test]
    fn an_error_jumps_a_visible_info() {
        let mut q = ToastQueue::default();
        q.push(Kind::Info, "a");
        q.push(Kind::Error, "boom");
        assert_eq!(q.visible().unwrap().text, "boom");
        assert_eq!(q.collapsed(), 1);
        q.dismiss();
        assert_eq!(q.visible().unwrap().text, "a");
    }

    #[test]
    fn repeats_are_dropped() {
        let mut q = ToastQueue::default();
        q.push(Kind::Info, "a");
        q.push(Kind::Info, "a");
        q.push(Kind::Info, "b");
        q.push(Kind::Info, "b");
        assert_eq!(q.collapsed(), 1);
    }
}
