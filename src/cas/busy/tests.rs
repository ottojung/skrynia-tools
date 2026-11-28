use super::*;

pub(super) fn drive(outcomes: Vec<PutOutcome>, attempts: usize) -> (Result<()>, usize) {
    let mut calls = 0;
    let mut seq = outcomes.into_iter();
    let r = run_attempts(attempts, || {
        calls += 1;
        seq.next()
            .ok_or_else(|| anyhow::anyhow!("unexpected extra attempt"))
    });
    (r, calls)
}

#[test]
fn busy_then_applied_counts_attempts() {
    let (r, calls) = drive(vec![PutOutcome::Busy, PutOutcome::Applied], 3);
    assert!(r.is_ok());
    assert_eq!(calls, 2);
}

#[test]
fn finite_budget_exhausts_without_extra_call() {
    let (r, calls) = drive(vec![PutOutcome::Busy; 3], 3);
    assert!(r.unwrap_err().to_string().contains("exhausted"));
    assert_eq!(calls, 3);
}

#[test]
fn conflict_and_busy_both_retry() {
    let (r, calls) = drive(
        vec![PutOutcome::Conflict, PutOutcome::Busy, PutOutcome::Applied],
        4,
    );
    assert!(r.is_ok());
    assert_eq!(calls, 3);
}
