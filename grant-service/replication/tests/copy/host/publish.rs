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
        let round = &mut links::Round::new(self.state().role == Role::Leader);
        links::settle_all(&self.metadata, &self.links, &self.path("public"), round).unwrap();
    }

    /// Another host leads a newer term.
    pub fn step_down(&self) {
        store::follow(&self.conn(), self.state().term).unwrap();
    }

    pub fn promote(&self, from: Role) -> i64 {
        store::lead(&mut self.conn(), from).unwrap()
    }
}
