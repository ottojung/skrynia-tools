use super::PutOutcome;
use super::run::run_attempts;

pub(super) fn drive(outs: Vec<PutOutcome>, n: usize) -> (anyhow::Result<()>, usize, Vec<usize>) {
    let mut c = 0;
    let mut seq = outs.into_iter();
    let mut b = Vec::new();
    let r = run_attempts(
        n,
        |i| {
            b.push(i);
            Ok(())
        },
        || {
            c += 1;
            seq.next()
                .ok_or_else(|| anyhow::anyhow!("unexpected extra attempt"))
        },
    );
    (r, c, b)
}

#[test]
fn busy_then_applied_counts_attempts() {
    let (r, calls, busy) = drive(vec![PutOutcome::Busy, PutOutcome::Applied], 3);
    assert!(r.is_ok());
    assert_eq!(calls, 2);
    assert_eq!(busy, vec![0]);
}

#[test]
fn finite_budget_exhausts_without_extra_call() {
    let (r, calls, busy) = drive(vec![PutOutcome::Busy; 3], 3);
    assert!(r.unwrap_err().to_string().contains("exhausted"));
    assert_eq!(calls, 3);
    assert_eq!(busy, vec![0, 1]);
}

#[test]
fn conflict_and_busy_both_retry() {
    let (r, calls, busy) = drive(
        vec![PutOutcome::Conflict, PutOutcome::Busy, PutOutcome::Applied],
        4,
    );
    assert!(r.is_ok());
    assert_eq!(calls, 3);
    assert_eq!(busy, vec![1]);
}
