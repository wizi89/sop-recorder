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

/// Deep review 2026-12-13: a page change queued behind a running query is
/// warmed up when that query ends. The old query's result must not end up as
/// the latest: a warm-up that finished first would be shadowed by the stale
/// result, and a step that cannot query (the abandoned cap) would miss the
/// field the page now shows.
#[test]
fn a_queued_warm_up_starts_only_after_the_stale_result_is_recorded() {
    let calls = Arc::new(AtomicUsize::new(0));
    let old_done = Arc::new(AtomicBool::new(false));
    let release_late = Arc::new(AtomicBool::new(false));
    let (n, done, late) = (calls.clone(), old_done.clone(), release_late.clone());
    let wait_for = |flag: &AtomicBool| {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !flag.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let c = checker(move |_| match n.fetch_add(1, Ordering::SeqCst) {
        // The query in flight when the page changes: it still sees the old page.
        0 => {
            wait_for(&done);
            QueryResult::Fields(vec![FIELD])
        }
        // The queued warm-up's first query: the new page.
        1 => QueryResult::Fields(vec![NEW]),
        // Held, so the cache is looked at between the two warm-up queries.
        _ => {
            wait_for(&late);
            QueryResult::Fields(vec![NEW])
        }
    });
    let running = c.clone();
    let old = std::thread::spawn(move || running.run_query(W, WARM_UP_DEADLINE));
    wait_until(|| calls.load(Ordering::SeqCst) == 1);
    c.page_changed(W);
    wait_until(|| {
        c.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&W)
    });

    // While the old result cannot be written, the warm-up must not start.
    let cache = c.cache.lock().unwrap_or_else(|e| e.into_inner());
    old_done.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(300));
    let started_early = calls.load(Ordering::SeqCst) > 1;
    drop(cache);
    old.join().unwrap();
    wait_until(|| {
        c.cache.lock().unwrap_or_else(|e| e.into_inner())[&W]
            .completions
            .len()
            >= 2
    });
    let fields = c.cache.lock().unwrap_or_else(|e| e.into_inner())[&W].fields_at(Instant::now());
    release_late.store(true, Ordering::SeqCst);
    assert!(
        !started_early,
        "the queued warm-up ran before the old result was recorded"
    );
    assert_eq!(fields, vec![NEW]);
}

/// Deep review of #188: a query that has returned is done, even while its
/// thread waits for the cache. Counted as still running past its deadline,
/// it would make the next step skip its fresh query as abandoned or hung.
#[test]
fn a_completed_query_waiting_for_the_cache_is_not_counted_as_running() {
    let c = checker(|_| QueryResult::Fields(vec![FIELD]));
    let cache = c.cache.lock().unwrap_or_else(|e| e.into_inner());
    let running = c.clone();
    let query = std::thread::spawn(move || running.run_query(W, Duration::from_millis(1)));
    wait_until(|| !c.busy(W));
    std::thread::sleep(Duration::from_millis(20));
    let (abandoned, hung) = (c.abandoned(), c.hung(W));
    drop(cache);
    query.join().unwrap();
    assert_eq!((abandoned, hung), (0, false));
    assert_eq!(
        c.cache.lock().unwrap_or_else(|e| e.into_inner())[&W].fields_at(Instant::now()),
        vec![FIELD]
    );
}

/// A result filed late (its thread waited for the cache) sorts by when its
/// query completed, so a query that completed after it stays the latest.
#[test]
fn a_result_filed_late_sorts_before_a_later_completion() {
    let now = Instant::now();
    let (older, newer) = (
        now - Duration::from_millis(50),
        now - Duration::from_millis(10),
    );
    let mut entry = Entry::default();
    entry.record(newer, vec![NEW], KEPT_COMPLETIONS);
    entry.record(older, vec![FIELD], KEPT_COMPLETIONS);
    assert_eq!(
        entry.completions,
        vec![(older, vec![FIELD]), (newer, vec![NEW])]
    );
    assert_eq!(entry.fields_at(now), vec![NEW]);
}

/// Deep review of #188: a result filed late, older than every kept
/// completion, is not evicted on arrival. A step triggered after it but
/// before the newer (empty) queries still masks the field it found.
#[test]
fn a_result_filed_late_is_not_evicted_on_arrival() {
    let now = Instant::now();
    let found_at = now - Duration::from_millis(500);
    let trigger = now - Duration::from_millis(400);
    let mut entry = Entry::default();
    for i in 0..KEPT_COMPLETIONS as u64 {
        entry.record(
            now - Duration::from_millis(300 - i),
            vec![],
            KEPT_COMPLETIONS,
        );
    }
    entry.record(found_at, vec![FIELD], KEPT_COMPLETIONS);
    assert_eq!(entry.completions.len(), KEPT_COMPLETIONS);
    assert_eq!(entry.completions[0], (found_at, vec![FIELD]));
    assert_eq!(entry.fields_at(trigger), vec![FIELD]);
}
