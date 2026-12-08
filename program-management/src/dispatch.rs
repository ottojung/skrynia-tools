use super::{Failure, ProgramId, Repository, mutation::apply, parse};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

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

fn run(repo: &impl Repository, req: &[u8]) -> Result<Option<ProgramId>, Failure> {
    let (secret, payload) = req.split_at_checked(32).ok_or(Failure::Denied)?;
    let expected = repo.verifier().ok().flatten().ok_or(Failure::Denied)?;
    let digest: [u8; 32] = Sha256::digest(secret).into();
    if !bool::from(digest.ct_eq(&expected)) {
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
