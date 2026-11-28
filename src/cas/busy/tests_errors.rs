use super::tests::drive;
use super::*;

#[test]
fn unknown_outcome_is_never_replayed() {
    let (r, calls) = drive(vec![PutOutcome::Unknown], 5);
    assert!(r.unwrap_err().to_string().contains("unknown"));
    assert_eq!(calls, 1);
}

#[test]
fn error_propagates_without_replay() {
    let mut calls = 0;
    let r = run_attempts(5, || {
        calls += 1;
        Err(anyhow::anyhow!("transport failed; outcome unknown"))
    });
    assert!(r.unwrap_err().to_string().contains("transport"));
    assert_eq!(calls, 1);
}

#[test]
fn zero_budget_is_rejected() {
    let (r, calls) = drive(vec![PutOutcome::Applied], 0);
    assert!(r.is_err());
    assert_eq!(calls, 0);
}
