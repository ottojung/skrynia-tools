use super::{Buffer, Memory, TRAMPOLINE, abi, scratch};

impl Buffer {
    pub(in super::super) fn invoke(
        &mut self,
        input: &[u8],
        capacity: usize,
        span: usize,
        op: u64,
    ) -> Result<Vec<u8>, &'static str> {
        let claim = self.claim.as_ref().ok_or("SQL buffer missing")?;
        let base = claim.base;
        let args_at = base.checked_add(span as u64).ok_or("SQL range overflow")?;
        let ram = &mut self.ram;
        let data_at = base + scratch::HEADER as u64;
        ram.write_at(data_at, input)
            .map_err(|_| "SQL input write")?;
        let mut args = [0; 40];
        for (chunk, n) in args.chunks_exact_mut(8).zip([
            base,
            claim.generation,
            input.len() as u64,
            capacity as u64,
            op,
        ]) {
            chunk.copy_from_slice(&n.to_le_bytes());
        }
        ram.write_at(args_at, &args)
            .map_err(|_| "SQL arguments write")?;
        scratch::ready(ram, claim).map_err(|_| "SQL buffer not ready")?;
        ram.seek(args_at).map_err(|_| "SQL argument seek")?;
        let status = unsafe {
            abi::eval(
                TRAMPOLINE.as_ptr() as u64,
                TRAMPOLINE.len() as u64,
                ram.0,
                ram.0,
            )
        };
        if status != 0 {
            return Err("SQL provider outcome unknown");
        }
        super::response::read(
            ram,
            base,
            data_at + input.len() as u64,
            args_at + 40,
            capacity,
        )
    }
}
