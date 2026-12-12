use super::{Failure, ProgramId, Repository, mutation::apply, parse, supervisor};

pub fn handle(repo: &impl Repository, request: &[u8]) -> Vec<u8> {
    match run(repo, request) {
        Ok(id) => {
            let mut out = 0i32.to_le_bytes().to_vec();
            out.extend(id.into_iter().flatten());
            out
        }
        Err(err) => (err as i32).to_le_bytes().to_vec(),
    }
}

/// Apply one already-authenticated payload (the worker path). The caller
/// owns authentication and the registry lease; this never locks itself.
pub fn execute(repo: &impl Repository, payload: &[u8]) -> Vec<u8> {
    match parse(payload).and_then(|op| apply(repo, op)) {
        Ok(id) => {
            let mut out = 0i32.to_le_bytes().to_vec();
            out.extend(id.into_iter().flatten());
            out
        }
        Err(err) => (err as i32).to_le_bytes().to_vec(),
    }
}

fn run(repo: &impl Repository, req: &[u8]) -> Result<Option<ProgramId>, Failure> {
    let (secret, payload) = req.split_at_checked(32).ok_or(Failure::Denied)?;
    if !supervisor::authenticated(repo.verifier().ok().flatten(), secret) {
        return Err(Failure::Denied);
    }
    let op = parse(payload)?;
    if !repo.try_lock()? {
        return Err(Failure::Busy);
    }
    let result = apply(repo, op);
    repo.unlock().map_err(|_| Failure::Uncertain)?;
    result
}
