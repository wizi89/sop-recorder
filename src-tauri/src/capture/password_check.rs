//! The password check of a step (privacy-capture D4-D6, amendments A1, A2).
//!
//! Platform-free: the query itself is a `FieldQuery`, which is UI Automation
//! on Windows (`capture::uia`) and a scripted closure in the tests, so every
//! timing and flag rule here is tested without a desktop.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::window_area::{visible_fields, Rect};

mod entry;
use entry::Entry;

/// Per-step budget in the active window mode: one to three windows, a first
/// query on Chromium up to about 400 ms (spike, design.md).
pub const ACTIVE_WINDOW_BUDGET: Duration = Duration::from_millis(500);
/// Per-step budget in monitor mode: a 14-window desktop took up to 1.75 s.
pub const MONITOR_BUDGET: Duration = Duration::from_millis(2000);
/// Queries past their deadline that may still be running before steps skip the
/// check and warm-ups stop (D6). A step never queries a window whose earlier
/// query is past its deadline, so the threads stuck in a hung window stop
/// growing once its first query is overdue, and once this many are stuck
/// nothing new is started.
pub const ABANDONED_CAP: usize = 2;
/// How long a warm-up query may run before it counts as abandoned. Longer than
/// a step's budget: at recording start every visible window is warmed up at
/// once on one UIA client, and a 14-window pass took up to 1.75 s in the
/// spike. Under the step budget, ordinary slow warm-ups counted as hanging
/// and the first steps skipped their check (review of #26).
pub const WARM_UP_DEADLINE: Duration = Duration::from_secs(5);
/// A window counts as checked after two completed queries this far apart
/// (A2): Chromium's first query on a new window is complete but empty.
pub const WARM_UP_GAP: Duration = Duration::from_millis(100);
/// When the extra warm-up after a step runs, counted from its trigger (#66): a
/// slow page has loaded by then, and the next step is checked against it.
pub const LATE_WARM_UP: Duration = Duration::from_millis(1500);
/// A page that changed is read again once it has been quiet this long (#129):
/// a reload or an error banner moves the fields after the late warm-up.
pub const PAGE_QUIET: Duration = Duration::from_millis(250);
/// ...and no later than this after the first change of a burst, so a page
/// that never stops changing (a caret, an animation) is still read.
pub const PAGE_CHANGE_MAX_WAIT: Duration = Duration::from_secs(1);

/// What one query of one window found.
#[derive(Debug, Clone, PartialEq)]
pub enum QueryResult {
    /// Password field rectangles, in desktop coordinates.
    Fields(Vec<Rect>),
    /// The query failed; the window may hold fields nobody saw.
    Failed(String),
    /// The window is not queried at all (A1): an elevated process answers with
    /// no fields and no error, which would read as "checked, nothing there".
    NotCheckable(&'static str),
    /// The window closed after the pixels were read, so nothing in it can have
    /// changed since: what was cached stands, and a window that was never
    /// checked is flagged as such already (8.1 run: closed windows flagged
    /// two steps in five on a real desktop).
    Gone,
}

/// One blocking query of one top-level window.
pub trait FieldQuery: Send + Sync {
    fn query(&self, hwnd: isize) -> QueryResult;
}

impl<F: Fn(isize) -> QueryResult + Send + Sync> FieldQuery for F {
    fn query(&self, hwnd: isize) -> QueryResult {
        self(hwnd)
    }
}

/// Completed queries kept per window. A step adds up to five (its own query,
/// the warm-up after it and the late one), so this leaves room for two steps'
/// worth and some event warm-ups to land between a step's trigger and its
/// check without pushing out the completion from before the trigger (#66).
const KEPT_COMPLETIONS: usize = 16;

/// The outcome of one step's check.
#[derive(Debug, Default, PartialEq)]
pub struct CheckOutcome {
    /// Visible parts of every known field, to fill before the PNG is written.
    pub masks: Vec<Rect>,
    /// Why the step is flagged; empty means checked and `ok`.
    pub flags: Vec<String>,
}

/// The per-recording password checker: cache, warm-ups and step checks, all
/// through one capped pool of running queries.
pub struct Checker {
    query: Arc<dyn FieldQuery>,
    budget: Duration,
    cache: Mutex<HashMap<isize, Entry>>,
    /// Every query still running: id, window, deadline.
    running: Mutex<Vec<(u64, isize, Instant)>>,
    next_id: AtomicU64,
    /// Windows whose page changed and is not read yet: first and last change.
    changes: Mutex<HashMap<isize, (Instant, Instant)>>,
    /// Windows whose page changed while a query on them was running: they
    /// are warmed up again when it ends, so the change is not lost.
    pending: Mutex<Vec<isize>>,
}

impl Checker {
    pub fn new(query: Arc<dyn FieldQuery>, budget: Duration) -> Arc<Self> {
        Arc::new(Self {
            query,
            budget,
            cache: Mutex::new(HashMap::new()),
            running: Mutex::new(Vec::new()),
            next_id: AtomicU64::new(0),
            changes: Mutex::new(HashMap::new()),
            pending: Mutex::new(Vec::new()),
        })
    }

    /// Queries still running past their deadline (D6). They cannot be
    /// cancelled, only abandoned; each one is a thread the hung app holds.
    fn abandoned(&self) -> usize {
        let now = Instant::now();
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|(_, _, deadline)| *deadline < now)
            .count()
    }

    /// A query of this window is still running past its deadline: the window
    /// is not answering, and another query would only be stuck beside it.
    fn hung(&self, hwnd: isize) -> bool {
        let now = Instant::now();
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|(_, h, deadline)| *h == hwnd && *deadline < now)
    }

    /// One query, registered while it runs and recorded in the cache when it
    /// completes with fields. It counts as abandoned once `allowed` has passed.
    fn run_query(self: &Arc<Self>, hwnd: isize, allowed: Duration) -> QueryResult {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, hwnd, Instant::now() + allowed));
        let result = self.query.query(hwnd);
        // Stamped when the query returned, not when the cache was free: the
        // result is filed in time order, so one written late (its thread
        // waited for the cache) never shadows a query that completed after
        // it, however the threads interleave.
        let completed_at = Instant::now();
        // Under the `running` lock, so a change queued by `page_changed`
        // lands either before this check or while the window is still busy.
        let was_pending = {
            let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
            running.retain(|(i, _, _)| *i != id);
            if running.iter().any(|(_, h, _)| *h == hwnd) {
                false
            } else {
                let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                let was_pending = pending.contains(&hwnd);
                pending.retain(|h| *h != hwnd);
                was_pending
            }
        };
        // After leaving `running`: waiting for the cache is not the query, so
        // it never makes a completed query count as hung or abandoned.
        if let QueryResult::Fields(fields) = &result {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            cache
                .entry(hwnd)
                .or_default()
                .record(completed_at, fields.clone(), KEPT_COMPLETIONS);
        }
        if was_pending {
            log::debug!("Password check: window {hwnd:#x} changed during a query, warming up");
            self.warm_up(hwnd);
        }
        result
    }

    /// Query a window twice, `WARM_UP_GAP` apart, so a step on it is checked
    /// (D5, A2). Runs under the same cap as step checks, and not twice at once
    /// for the same window.
    pub fn warm_up(self: &Arc<Self>, hwnd: isize) {
        if self.abandoned() >= ABANDONED_CAP {
            return;
        }
        if self.busy(hwnd) {
            return;
        }
        let checker = self.clone();
        std::thread::spawn(move || {
            if let QueryResult::Fields(_) = checker.run_query(hwnd, WARM_UP_DEADLINE) {
                std::thread::sleep(WARM_UP_GAP);
                checker.run_query(hwnd, WARM_UP_DEADLINE);
            }
        });
    }

    /// A query of this window is running.
    fn busy(&self, hwnd: isize) -> bool {
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|(_, h, _)| *h == hwnd)
    }

    /// The page in a window changed (#129): a reload, a banner, a field
    /// moved. The window is warmed up once the changes pause for
    /// `PAGE_QUIET`, at most `PAGE_CHANGE_MAX_WAIT` after the first, so the
    /// next step is checked against the page as it is now. A change while a
    /// query on the window runs is warmed up after that query.
    pub fn page_changed(self: &Arc<Self>, hwnd: isize) {
        let now = Instant::now();
        {
            let mut changes = self.changes.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((_, last)) = changes.get_mut(&hwnd) {
                *last = now;
                return;
            }
            changes.insert(hwnd, (now, now));
        }
        let checker = self.clone();
        std::thread::spawn(move || {
            loop {
                let wait = {
                    let mut changes = checker.changes.lock().unwrap_or_else(|e| e.into_inner());
                    let (first, last) = changes[&hwnd];
                    let due = (last + PAGE_QUIET).min(first + PAGE_CHANGE_MAX_WAIT);
                    let wait = due.saturating_duration_since(Instant::now());
                    if wait.is_zero() {
                        changes.remove(&hwnd);
                    }
                    wait
                };
                if wait.is_zero() {
                    break;
                }
                std::thread::sleep(wait);
            }
            // Checked and queued under the `running` lock, so the running
            // query cannot end in between and miss the queued window.
            let queued = {
                let running = checker.running.lock().unwrap_or_else(|e| e.into_inner());
                let busy = running.iter().any(|(_, h, _)| *h == hwnd);
                if busy {
                    let mut pending = checker.pending.lock().unwrap_or_else(|e| e.into_inner());
                    if !pending.contains(&hwnd) {
                        pending.push(hwnd);
                    }
                }
                busy
            };
            if queued {
                log::debug!("Password check: window {hwnd:#x} changed, warm-up queued");
            } else {
                log::debug!("Password check: window {hwnd:#x} changed, warming up");
                checker.warm_up(hwnd);
            }
        });
    }

    /// A password field received focus (D5). Typing a password needs focus,
    /// so this catches the field a page inserted without any window event.
    pub fn note_focused_field(&self, hwnd: isize, field: Rect) {
        if field.is_empty() {
            return;
        }
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let focused = &mut cache.entry(hwnd).or_default().focused;
        if !focused.iter().any(|(_, f)| *f == field) {
            focused.push((Instant::now(), field));
        }
    }

    /// Check one step: `windows` are those visible in its saved area with
    /// their visible parts (D4), `focusless` those of them that never take
    /// focus (`window_area::focusless_windows`), `trigger_at` is when its
    /// click or Return key arrived, `pixels_at` is when its pixels were read.
    ///
    /// Masks the union of cached and fresh fields (D5) and flags every case
    /// where a field may have been missed.
    pub fn check(
        self: &Arc<Self>,
        windows: &[(isize, Vec<Rect>)],
        focusless: &[isize],
        trigger_at: Instant,
        pixels_at: Instant,
        foreground_changed: bool,
    ) -> CheckOutcome {
        let trigger_at = trigger_at.min(pixels_at);
        let mut flags = Vec::new();
        // Every real area holds at least one window (the desktop covers each
        // monitor), so an empty list means the window list could not be read,
        // and nothing was checked.
        if windows.is_empty() {
            flags.push("no window was found in the saved area; nothing was checked".to_string());
        }
        if foreground_changed {
            flags.push("the foreground window changed while the pixels were read".to_string());
        }

        // Taken before the fresh queries write to the cache. What it knew at
        // the trigger comes from `fields_at`, not from the newest result:
        // queries keep completing between the trigger and this check.
        let cached: HashMap<isize, Entry> = {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            windows
                .iter()
                .map(|(h, _)| (*h, cache.get(h).cloned().unwrap_or_default()))
                .collect()
        };
        // A window that never takes focus (a hover card, a tooltip) cannot
        // have a password typed into it, so it is not held to "checked
        // twice" (#129). It is still queried below, and its fields masked.
        for (hwnd, _) in windows {
            if !focusless.contains(hwnd) && !cached[hwnd].checked_before(pixels_at) {
                flags.push(format!(
                    "window {hwnd:#x} had not been checked twice before the step"
                ));
            }
        }

        let mut fresh: HashMap<isize, Vec<Rect>> = HashMap::new();
        if self.abandoned() >= ABANDONED_CAP {
            flags.push(format!(
                "{ABANDONED_CAP} earlier checks are still hanging; this step was not checked"
            ));
        } else if !windows.is_empty() {
            // One thread per window, so the budget covers the slowest window
            // rather than the sum: in the 8.1 run two Chrome windows at ~400 ms
            // each ran a step past 500 ms one after the other.
            let (tx, rx) = mpsc::channel();
            let mut asked = 0;
            for (hwnd, _) in windows {
                if self.hung(*hwnd) {
                    flags.push(format!(
                        "window {hwnd:#x} is not answering an earlier check; this step did not check it"
                    ));
                    continue;
                }
                let (tx, checker, hwnd, budget) = (tx.clone(), self.clone(), *hwnd, self.budget);
                std::thread::spawn(move || {
                    let _ = tx.send((hwnd, checker.run_query(hwnd, budget)));
                });
                asked += 1;
            }

            let deadline = Instant::now() + self.budget;
            for _ in 0..asked {
                match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok((hwnd, QueryResult::Fields(found))) => {
                        if found.iter().any(Rect::is_empty) {
                            flags.push(format!("window {hwnd:#x} has a field still being built"));
                        }
                        fresh.insert(hwnd, found.into_iter().filter(|r| !r.is_empty()).collect());
                    }
                    Ok((hwnd, QueryResult::Failed(e))) => {
                        flags.push(format!("window {hwnd:#x} could not be checked: {e}"));
                    }
                    Ok((_, QueryResult::Gone)) => {}
                    Ok((hwnd, QueryResult::NotCheckable(why))) => {
                        flags.push(format!("window {hwnd:#x} is not checked: {why}"));
                    }
                    Err(_) => {
                        // The queries still running are abandoned and count
                        // against the cap.
                        flags.push(format!(
                            "the check ran out of its {} ms budget",
                            self.budget.as_millis()
                        ));
                        break;
                    }
                }
            }
        }

        let mut masks = Vec::new();
        for (hwnd, visible) in windows {
            let mut fields = cached[hwnd].fields_at(trigger_at);
            if let Some(found) = fresh.get(hwnd) {
                let same = found.len() == fields.len() && found.iter().all(|f| fields.contains(f));
                if !same {
                    flags.push(format!(
                        "window {hwnd:#x}: password fields changed since the last check"
                    ));
                }
                fields.extend(
                    found
                        .iter()
                        .filter(|f| !fields.contains(f))
                        .copied()
                        .collect::<Vec<_>>(),
                );
            }
            masks.extend(visible_fields(&fields, visible));
        }
        // Read every window again after the step (#66): a click navigates,
        // switches a tab or opens a menu, and the next step's cache must
        // describe that page, not the one this step saw. The step's own
        // masks above are already settled.
        // A slow page is read once more when it has loaded.
        let hwnds: Vec<isize> = windows.iter().map(|(h, _)| *h).collect();
        for hwnd in &hwnds {
            self.warm_up(*hwnd);
        }
        let checker = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(LATE_WARM_UP.saturating_sub(trigger_at.elapsed()));
            for hwnd in hwnds {
                checker.warm_up(hwnd);
            }
        });
        CheckOutcome { masks, flags }
    }

    /// Completions and fields per window, for the live test's printout.
    #[cfg(test)]
    pub fn debug_cache(&self) -> Vec<(isize, usize, Vec<Rect>)> {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(h, e)| (*h, e.completions.len(), e.fields_at(Instant::now())))
            .collect()
    }

    #[cfg(test)]
    fn seed(&self, hwnd: isize, fields: Vec<Rect>, completions: Vec<Instant>) {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).insert(
            hwnd,
            Entry {
                completions: completions
                    .into_iter()
                    .map(|c| (c, fields.clone()))
                    .collect(),
                focused: Vec::new(),
            },
        );
    }
}

/// Keeps the warm-up triggers of a recording running (D5); dropping it stops
/// them. Off Windows there are none, and nothing ever constructs one.
#[cfg(windows)]
pub use super::uia::Watch;

#[cfg(not(windows))]
pub struct Watch;

#[cfg(test)]
mod tests;
