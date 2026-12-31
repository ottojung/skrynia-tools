use super::*;

impl Twin {
    pub fn check(&self) {
        let (m, state) = (&self.f.metadata, &self.state);
        for (id, token) in &self.grants {
            assert_eq!(
                m.inspect(id, token).unwrap(),
                state.inspect(id, token).unwrap()
            );
        }
        let list = m.list(&self.grants[0].1, "*", 100, None).unwrap();
        assert_eq!(list, state.list(&self.grants[0].1, "*", 100, None).unwrap());
    }
}
