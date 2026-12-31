use super::*;

mod cas;
mod expiry;
mod quota;

/// Start these many calls together and return their results in order.
fn together<T: Send>(count: usize, call: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let start = Barrier::new(count);
    let run = |i| {
        start.wait();
        call(i)
    };
    let run = &run;
    thread::scope(|scope| {
        let tasks: Vec<_> = (0..count).map(|i| scope.spawn(move || run(i))).collect();
        tasks.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

/// Exactly this many succeed; every other call has this denial.
fn assert_winners(results: &[skrynia_grant_database::Result<()>], winners: usize, denial: Denial) {
    let denied = denied(denial);
    let lost = results.iter().filter(|r| **r == denied).count();
    let won = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(
        (won, lost),
        (winners, results.len() - winners),
        "{results:?}"
    );
}
