//! What the recorder knows about one window's password fields (D5): every
//! completed query with its time, and the fields focus reported.

use std::time::Instant;

use super::WARM_UP_GAP;
use crate::capture::window_area::Rect;

/// What the recorder knows about one window's password fields (D5).
///
/// Every result is kept with its time, never overwritten: a step's check needs
/// what was known at its trigger, and a query that finishes after the trigger
/// (a submitted login, the field gone) must not erase the field the pixels
/// still show.
#[derive(Debug, Clone, Default)]
pub(super) struct Entry {
    /// The latest completed queries and what each found, oldest first.
    pub(super) completions: Vec<(Instant, Vec<Rect>)>,
    /// Fields reported by focus, with when.
    pub(super) focused: Vec<(Instant, Rect)>,
}

impl Entry {
    /// File a completed query by when it completed, oldest first, keeping
    /// `keep`: `fields_at` reads the order as time. Over the cap the oldest
    /// other entry goes, never the one just filed: a result filed late may be
    /// what a step's trigger still needs (a field the newer queries no longer
    /// find).
    pub(super) fn record(&mut self, at: Instant, fields: Vec<Rect>, keep: usize) {
        let i = self.completions.partition_point(|(c, _)| *c <= at);
        self.completions.insert(i, (at, fields));
        if self.completions.len() > keep {
            self.completions.remove(if i == 0 { 1 } else { 0 });
        }
    }

    /// Two completed queries at least `WARM_UP_GAP` apart before `t` (A2).
    pub(super) fn checked_before(&self, t: Instant) -> bool {
        Self::checked_between(&self.completions, None, t)
    }

    /// Two completed queries at least `WARM_UP_GAP` apart, after `since`
    /// (when given) and not after `t`.
    fn checked_between(
        completions: &[(Instant, Vec<Rect>)],
        since: Option<Instant>,
        t: Instant,
    ) -> bool {
        let done: Vec<Instant> = completions
            .iter()
            .map(|(c, _)| *c)
            .filter(|c| *c <= t && since.is_none_or(|s| *c > s))
            .collect();
        match (done.first(), done.last()) {
            (Some(first), Some(last)) => done.len() >= 2 && *last - *first >= WARM_UP_GAP,
            _ => false,
        }
    }

    /// Every field that may be on pixels taken after the trigger at `t`: the
    /// last query before `t`, every query after it (a field that showed up
    /// later is masked too; masking too much is safe), and each focused field
    /// until two queries after its focus and after the last query that found
    /// it, both before `t`, have found it gone.
    ///
    /// Keyed on the trigger, not the pixel read (#66, ADR 0002): nothing
    /// completed after the trigger removes a field.
    pub(super) fn fields_at(&self, t: Instant) -> Vec<Rect> {
        let mut fields: Vec<Rect> = Vec::new();
        let mut add = |f: &Rect| {
            if !fields.contains(f) {
                fields.push(*f);
            }
        };
        let last_before = self.completions.iter().rposition(|(c, _)| *c <= t);
        for (i, (c, found)) in self.completions.iter().enumerate() {
            if Some(i) == last_before || *c > t {
                found.iter().for_each(&mut add);
            }
        }
        for (at, field) in &self.focused {
            // Counted from the last query that still found it, not from the
            // focus: the queries while the password is typed find the field,
            // and after a reload it is gone from where it was (#144 run).
            let last_seen = self
                .completions
                .iter()
                .filter(|(c, f)| *c > *at && *c <= t && f.contains(field))
                .map(|(c, _)| *c)
                .max()
                .unwrap_or(*at);
            let confirmed_gone = Self::checked_between(&self.completions, Some(last_seen), t);
            if !confirmed_gone {
                add(field);
            }
        }
        fields
    }
}
