use super::*;

impl Host {
    pub fn publish(&self, key: &str) {
        if let Ok(v) = self.metadata.head(key) {
            self.metadata
                .begin_publish(&self.token, key, &v.sha256)
                .unwrap();
            self.settle();
        }
    }

    pub fn unpublish(&self, key: &str) {
        self.metadata.begin_unpublish(&self.token, key).unwrap();
        self.settle();
    }

    pub fn settle(&self) {
        links::settle(&self.metadata, &self.links, &self.path("public"), 1000).unwrap();
    }

    pub fn promote(&self, from: Role) -> i64 {
        store::lead(&mut self.conn(), from).unwrap()
    }
}
