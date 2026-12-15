use super::{ABANDONED, ACTIVE, COMPLETE, Claim, EIO, FREE, PREPARING, READY, ScratchMemory};

pub fn ready(ram: &mut impl ScratchMemory, claim: &Claim) -> Result<(), i32> {
    if ram.cas(claim.base, PREPARING, READY)? == PREPARING {
        Ok(())
    } else {
        Err(EIO)
    }
}

/// An uncertain reply does not permit reuse while the provider is active.
/// Its final transition from ABANDONED to FREE hands ownership back.
pub fn release(ram: &mut impl ScratchMemory, claim: Claim) -> Result<(), i32> {
    let mut observed = ram.cas(claim.base, PREPARING, FREE)?;
    loop {
        let desired = match observed {
            FREE | ABANDONED | PREPARING => return Ok(()),
            READY | COMPLETE => FREE,
            ACTIVE => ABANDONED,
            _ => return Err(EIO),
        };
        let next = ram.cas(claim.base, observed, desired)?;
        if next == observed {
            return Ok(());
        }
        observed = next;
    }
}
