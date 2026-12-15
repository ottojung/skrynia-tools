use super::fixture::Fixture;
use libskrynia::{Syscalls, boot::Kernel};
use skrynia_sqlite_provider::{shared, sql_publication};
impl Fixture {
    pub fn call(
        &self,
        request: serde_json::Value,
        bad_range: bool,
    ) -> Result<serde_json::Value, String> {
        let bytes = serde_json::to_vec(&request).unwrap();
        let root = self.dir.path();
        std::fs::write(root.join("root.wasm"), super::wasm::module(bytes.len())).unwrap();
        let kernel = Kernel::start_with_syscalls(
            &root.join("root.wasm"),
            &root.join("op"),
            &root.join("user"),
            Syscalls::optimized([sql_publication(self.db.clone(), self.state.clone()).unwrap()])
                .unwrap(),
        )?;
        let size = shared::HEADER + bytes.len() + if bad_range { 0 } else { 4096 };
        kernel.ram().truncate(size as i64, size as i64).unwrap();
        kernel.ram().write(1, &1u64.to_le_bytes()).unwrap();
        kernel.ram().write(shared::HEADER as u64, &bytes).unwrap();
        kernel.ram().write_byte(0, shared::READY).unwrap();
        let out = kernel.invoke(b"").map_err(|e| format!("{e:?}"))?;
        let len = i64::from_le_bytes(out.try_into().unwrap()) as usize;
        let mut response = vec![0; len];
        assert_eq!(
            kernel
                .ram()
                .read((shared::HEADER + bytes.len()) as u64, &mut response)
                .unwrap(),
            len
        );
        serde_json::from_slice(&response).map_err(|e| e.to_string())
    }
}
