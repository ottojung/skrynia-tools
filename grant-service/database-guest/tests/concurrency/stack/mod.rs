use super::*;

mod entropy;
mod kernel;

pub use entropy::Entropy;

/// One kernel with the grant guest, over a real database and directories.
pub struct Stack {
    pub dir: tempfile::TempDir,
    pub database: Database,
    pub metadata: Metadata<Database>,
    pub root: String,
    pub token: String,
    kernel: Kernel,
}

impl Stack {
    pub fn call(&self, mut req: Value, body: &[u8]) -> (Value, Vec<u8>) {
        req["v"] = json!(1);
        let input = skrynia_grant_wire::encode(&req, body).unwrap();
        let out = self.kernel.invoke(&input).expect("invoke");
        let len = u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
        let header = serde_json::from_slice(&out[4..4 + len]).unwrap();
        (header, out[4 + len..].to_vec())
    }

    pub fn succeeds(&self, req: Value, body: &[u8]) -> Value {
        let (r, _) = self.call(req, body);
        assert_eq!(r["ok"], true, "{r}");
        r
    }

    pub fn fails(&self, req: Value, body: &[u8]) {
        let (r, _) = self.call(req, body);
        assert_eq!(r["ok"], false, "{r}");
    }

    pub fn version_files(&self) -> usize {
        fs::read_dir(self.versions()).unwrap().count()
    }

    pub fn versions(&self) -> std::path::PathBuf {
        self.dir.path().join("user/grant-service/versions")
    }
}
