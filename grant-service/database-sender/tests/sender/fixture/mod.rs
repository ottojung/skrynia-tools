use super::*;

mod delivery;
mod start;
pub struct Fixture {
    pub _dir: tempfile::TempDir,
    pub metadata: Metadata<Database>,
    pub user: String,
}

impl Fixture {
    pub fn write(&self, key: &str) {
        let version = self.metadata.reserve_version(0).unwrap();
        self.metadata.reserve_upload_bytes(&version, 0, 1).unwrap();
        let v = ObjectVersion {
            version,
            bytes: 1,
            sha256: digest(b"x"),
        };
        self.metadata.create(&self.user, key, &v).unwrap();
    }
}
