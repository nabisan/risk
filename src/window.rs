use std::collections::VecDeque;

use time_ns::{Span, Time};

#[derive(Clone, Debug)]
pub(crate) struct Window {
    span: Span,
    times: VecDeque<Time>,
}

impl Window {
    pub(crate) fn new(span: Span) -> Window {
        Window {
            span,
            times: VecDeque::new(),
        }
    }

    pub(crate) fn count(&mut self, now: Time) -> u32 {
        if let Some(edge) = now.checked_sub(self.span) {
            while self.times.front().is_some_and(|&t| t <= edge) {
                self.times.pop_front();
            }
        }
        u32::try_from(self.times.len()).unwrap_or(u32::MAX)
    }

    pub(crate) fn push(&mut self, now: Time) {
        self.times.push_back(now);
    }

    pub(crate) fn respan(&mut self, span: Span) {
        self.span = span;
    }
}
