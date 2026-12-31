use super::*;

impl Host {
    pub fn stage(&self, data: &[u8]) -> ObjectVersion {
        let version = self.metadata.reserve_version(0).unwrap();
        self.metadata
            .reserve_upload_bytes(&version, 0, data.len() as u64)
            .unwrap();
        fs::write(self.path("versions").join(&version), data).unwrap();
        ObjectVersion {
            bytes: data.len() as u64,
            sha256: digest(data),
            version,
        }
    }

    pub fn write(&self, key: &str, data: &[u8]) {
        let v = self.stage(data);
        let m = &self.metadata;
        if m.head(key).is_ok() {
            m.modify(&self.token, key, None, &v).unwrap();
        } else {
            m.create(&self.token, key, &v).unwrap();
        }
    }

    pub fn delete(&self, key: &str) {
        let _ = self.metadata.delete(&self.token, key, None);
    }

    pub fn delegate(&self, scope: &str, e: &mut Entropy) -> IssuedGrant {
        let spec = GrantSpec {
            locations: scope.into(),
            operations: Operation::ALL.to_vec(),
            max_bytes: 1_000_000_000,
            max_objects: 1_000_000,
        };
        self.metadata.delegate(&self.token, spec, e).unwrap()
    }
}
