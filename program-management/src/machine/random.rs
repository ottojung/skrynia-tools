use super::{Failure, ProgramId, Transport, wire};
pub fn id(t: &impl Transport) -> Result<ProgramId, Failure> {
    let mut frame = vec![11];
    frame.extend_from_slice(&256u32.to_le_bytes());
    let (count, bytes) = wire::call(t, &frame, 32)?;
    if count != 32 {
        return Err(Failure::Uncertain);
    }
    bytes.try_into().map_err(|_| Failure::Uncertain)
}
