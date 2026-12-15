use super::{Buffer, Memory, scratch};

impl Buffer {
    pub(in super::super) fn invoke(
        &mut self,
        trampoline: &[u8],
        input: &[u8],
        capacity: usize,
        span: usize,
        op: u64,
    ) -> Result<Vec<u8>, &'static str> {
        let claim = self.claim.as_ref().ok_or("FFI buffer missing")?;
        let args_at = claim
            .base
            .checked_add(span as u64)
            .ok_or("FFI range overflow")?;
        let ram = &mut self.ram;
        let data_at = claim.base + scratch::HEADER as u64;
        ram.write_at(data_at, input)
            .map_err(|_| "FFI input write")?;
        super::arguments::write(
            ram,
            args_at,
            [
                claim.base,
                claim.generation,
                input.len() as u64,
                capacity as u64,
                op,
            ],
        )?;
        scratch::ready(ram, claim).map_err(|_| "FFI buffer not ready")?;
        ram.seek(args_at).map_err(|_| "FFI argument seek")?;
        super::arguments::invoke(ram, trampoline)?;
        super::response::read(
            ram,
            claim.base,
            data_at + input.len() as u64,
            args_at + 40,
            capacity,
        )
    }
}
