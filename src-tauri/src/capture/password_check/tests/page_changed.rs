//! #129: a page that changes after a step's warm-ups is read again, and a
//! window that never takes focus is not held to "checked twice".

use super::*;

const NEW: Rect = Rect::new(300, 400, 500, 430);

/// Waits until `done` holds, at most 3 s: the warm-ups run on threads of
/// their own.
fn wait_until(done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !done() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn counting(calls: &Arc<AtomicUsize>) -> impl Fn(isize) -> QueryResult {
    let calls = calls.clone();
    move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        QueryResult::Fields(vec![])
    }
}

/// The #126 reload: the cache holds the field where it was, the page reloads
/// with a banner that pushes it down, and nothing else reads the window
/// before the next step. That step masks the field where it is now only.
#[test]
fn a_page_change_reads_the_window_so_the_next_step_has_no_stale_mask() {
    let moved = Arc::new(AtomicBool::new(false));
    let now_moved = moved.clone();
    let c = checker(move |_| {
        QueryResult::Fields(vec![if now_moved.load(Ordering::SeqCst) {
            NEW
        } else {
            FIELD
        }])
    });
    warmed(&c, W, vec![FIELD]);
    moved.store(true, Ordering::SeqCst);
    c.page_changed(W);
    wait_until(|| {
        c.cache.lock().unwrap_or_else(|e| e.into_inner())[&W]
            .completions
            .iter()
            .filter(|(_, f)| *f == vec![NEW])
            .count()
            >= 2
    });
    let next = Instant::now();
    assert_eq!(
        c.check(&one_window(), &[], next, next, false),
        CheckOutcome {
            masks: vec![NEW],
            flags: vec![]
        }
    );
}

/// A page fires many events while it loads: one warm-up (two queries) for
/// the whole burst.
#[test]
fn a_burst_of_page_changes_runs_one_warm_up() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = checker(counting(&calls));
    for _ in 0..50 {
        c.page_changed(W);
    }
    std::thread::sleep(PAGE_QUIET + WARM_UP_GAP + Duration::from_millis(300));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

/// A page that never stops changing (a blinking caret) is still read, no
/// later than `PAGE_CHANGE_MAX_WAIT` after its first change.
#[test]
fn a_page_that_keeps_changing_is_read_within_the_max_wait() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = checker(counting(&calls));
    let start = Instant::now();
    while start.elapsed() < PAGE_CHANGE_MAX_WAIT + Duration::from_millis(300) {
        c.page_changed(W);
        std::thread::sleep(PAGE_QUIET / 5);
    }
    assert!(calls.load(Ordering::SeqCst) >= 1);
}

/// A change while a query on the window runs is not dropped: the warm-up
/// runs when that query ends.
#[test]
fn a_page_change_during_a_running_query_is_read_after_it() {
    let calls = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(AtomicBool::new(false));
    let (counted, released) = (calls.clone(), release.clone());
    let c = checker(move |_| {
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            while !released.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        QueryResult::Fields(vec![])
    });
    let running = c.clone();
    std::thread::spawn(move || running.run_query(W, WARM_UP_DEADLINE));
    wait_until(|| calls.load(Ordering::SeqCst) == 1);
    c.page_changed(W);
    std::thread::sleep(PAGE_QUIET + Duration::from_millis(100));
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "nothing beside the running query"
    );
    release.store(true, Ordering::SeqCst);
    wait_until(|| calls.load(Ordering::SeqCst) >= 3);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

/// A hover card or tooltip shows up with the click and was never warmed up.
/// It cannot take focus, so no password is typed into it: the step is not
/// flagged for it.
#[test]
fn a_never_checked_focusless_window_does_not_flag_the_step() {
    let c = checker(|_| QueryResult::Fields(vec![]));
    let now = Instant::now();
    assert_eq!(
        c.check(&one_window(), &[W], now, now, false),
        CheckOutcome::default()
    );
}

/// The focusless window is still queried, and a field it reports is masked.
#[test]
fn a_focusless_window_is_still_queried_and_its_field_masked() {
    let c = checker(|_| QueryResult::Fields(vec![FIELD]));
    let now = Instant::now();
    let out = c.check(&one_window(), &[W], now, now, false);
    assert_eq!(out.masks, vec![FIELD]);
    assert!(
        !out.flags
            .iter()
            .any(|f| f.contains("not been checked twice")),
        "{:?}",
        out.flags
    );
}

/// Only the focusless window is exempt: another never-checked window in the
/// same step still flags it.
#[test]
fn a_never_checked_window_that_takes_focus_still_flags_the_step() {
    let c = checker(|_| QueryResult::Fields(vec![]));
    let windows = vec![(W, vec![WHOLE]), (0x20, vec![WHOLE])];
    let now = Instant::now();
    let out = c.check(&windows, &[W], now, now, false);
    assert_eq!(
        out.flags,
        vec!["window 0x20 had not been checked twice before the step".to_string()]
    );
}
