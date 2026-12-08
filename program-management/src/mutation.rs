use super::{Failure, Operation, ProgramId, Repository};

pub fn apply(repo: &impl Repository, op: Operation<'_>) -> Result<Option<ProgramId>, Failure> {
    match op {
        Operation::Create(code) => {
            for _ in 0..16 {
                let id = repo.random_id()?;
                if !repo.exists(&id)? {
                    repo.invalidate(&id)?;
                    repo.publish(&id, code)?;
                    return Ok(Some(id));
                }
            }
            Err(Failure::Collision)
        }
        Operation::Modify(id, code) => {
            if !repo.exists(&id)? {
                return Err(Failure::Missing);
            }
            repo.invalidate(&id)?;
            repo.publish(&id, code)?;
            Ok(None)
        }
        Operation::Delete(id) => {
            if !repo.exists(&id)? {
                return Err(Failure::Missing);
            }
            repo.invalidate(&id)?;
            repo.delete(&id)?;
            Ok(None)
        }
    }
}
