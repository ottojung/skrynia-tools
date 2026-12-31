use super::*;

pub(super) fn signed(n: u64) -> Result<Cell> {
    let n = i64::try_from(n).map_err(|_| Error::Database)?;
    Ok(Cell::Integer(n))
}

pub(super) fn settle(p: &mut Plan, receipt: &Receipt) -> Result<()> {
    let id = cell(&receipt.id);
    let (sql, params, error) = match receipt.outcome {
        Outcome::Ack => (
            "DELETE FROM outbox WHERE subscription=?1",
            vec![id],
            Error::Database,
        ),
        Outcome::Retire => (
            "DELETE FROM subscriptions WHERE id=?1",
            vec![id],
            Error::Database,
        ),
        Outcome::Retry => (
            "UPDATE outbox SET attempts=?2,next_at=?3 WHERE subscription=?1 AND attempts<?2",
            vec![
                id,
                Cell::Integer(receipt.attempts as i64),
                signed(receipt.next_at)?,
            ],
            Error::Push("stale_receipt"),
        ),
    };
    p.change(sql, params, error);
    Ok(())
}
