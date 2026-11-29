use super::PutOutcome;
use super::run::run_attempts;
use super::tests::drive;

#[test]
fn unknown_outcome_is_never_replayed() {
    let (r, calls, busy) = drive(vec![PutOutcome::Unknown], 5);
    assert!(r.unwrap_err().to_string().contains("unknown"));
    assert_eq!(calls, 1);
    assert!(busy.is_empty());
}

#[test]
fn error_propagates_without_replay() {
    let mut calls = 0;
    let mut busy_calls = 0;
    let r = run_attempts(
        5,
        |_| {
            busy_calls += 1;
            Ok(())
        },
        || {
            calls += 1;
            Err(anyhow::anyhow!("transport failed; outcome unknown"))
        },
    );
    assert!(r.unwrap_err().to_string().contains("transport"));
    assert_eq!(calls, 1);
    assert_eq!(busy_calls, 0);
}

#[test]
fn on_busy_error_propagates() {
    let mut calls = 0;
    let r = run_attempts(
        3,
        |_| Err(anyhow::anyhow!("delay failed")),
        || {
            calls += 1;
            Ok(PutOutcome::Busy)
        },
    );
    assert!(r.unwrap_err().to_string().contains("delay failed"));
    assert_eq!(calls, 1);
}

#[test]
fn zero_budget_is_rejected() {
    let (r, calls, busy) = drive(vec![PutOutcome::Applied], 0);
    assert!(r.is_err());
    assert_eq!(calls, 0);
    assert!(busy.is_empty());
}
