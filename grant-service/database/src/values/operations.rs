use super::*;

pub(crate) fn mask(operations: &[Operation]) -> Result<i64> {
    let mut out = 0;
    for op in operations {
        let bit = bit(*op);
        if out & bit != 0 {
            return Err(skrynia_grant_model::Error::InvalidOperations.into());
        }
        out |= bit;
    }
    Ok(out)
}

pub(crate) fn bit(op: Operation) -> i64 {
    match op {
        Operation::Create => 1,
        Operation::Modify => 2,
        Operation::Delete => 4,
        Operation::List => 8,
        Operation::Delegate => 16,
        Operation::Subscribe => 32,
        Operation::Publish => 64,
    }
}

pub(crate) fn operations(bits: i64) -> Result<Vec<Operation>> {
    if !(0..=127).contains(&bits) {
        return Err(Error::Database);
    }
    Ok(Operation::ALL
        .into_iter()
        .filter(|op| bits & bit(*op) != 0)
        .collect())
}
