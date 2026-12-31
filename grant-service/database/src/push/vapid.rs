use super::*;

impl<E: Executor> Metadata<E> {
    pub fn local_vapid(&self) -> Result<Vapid> {
        let [private, public] = self.vapid_row()?;
        Ok(Vapid {
            private_key: text(&private)?,
            public_key: text(&public)?,
        })
    }

    pub fn vapid(&self) -> Result<String> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT vapid_public FROM push_config WHERE singleton=1",
            vec![],
        );
        text(&one(&p.run(&self.executor)?[0])?[0])
    }

    pub(super) fn vapid_row(&self) -> Result<[Cell; 2]> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT vapid_private,vapid_public FROM push_config WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        one(&r[0])?.to_vec().try_into().map_err(|_| Error::Database)
    }
}
