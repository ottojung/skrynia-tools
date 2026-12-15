use super::fixture::Fixture;
use libskrynia::{Syscalls, boot::Kernel};
use skrynia_sqlite_provider::sql_publication;
impl Fixture {
    pub fn call(
        &self,
        request: serde_json::Value,
        bad_range: bool,
    ) -> Result<serde_json::Value, String> {
        let bytes = serde_json::to_vec(&request).unwrap();
        let root = self.dir.path();
        std::fs::write(
            root.join("root.wasm"),
            super::wasm::module(&bytes, bad_range),
        )
        .unwrap();
        let kernel = Kernel::start_with_syscalls(
            &root.join("root.wasm"),
            &root.join("op"),
            &root.join("user"),
            Syscalls::optimized([sql_publication(self.db.clone(), self.state.clone()).unwrap()])
                .unwrap(),
        )?;
        let out = kernel.invoke(b"").map_err(|e| format!("{e:?}"))?;
        serde_json::from_slice(&out).map_err(|e| e.to_string())
    }
}
