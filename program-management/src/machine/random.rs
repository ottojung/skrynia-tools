//! Secret program ID minting from kernel entropy.
use super::Failure;
use crate::ProgramId;
use skrynia_native_service::direct;

pub fn id() -> Result<ProgramId, Failure> {
    let mut id = [0u8; 32];
    direct::fill(&mut id).map_err(|_| Failure::Uncertain)?;
    Ok(id)
}
