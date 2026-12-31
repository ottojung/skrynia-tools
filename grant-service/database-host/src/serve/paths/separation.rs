use super::{Error, Paths, canonicalize};

impl Paths {
    pub fn check_separation(&self) -> Result<(), Error> {
        let exposed = canonicalize(&self.public)?;
        for p in [&self.ram, &self.user, &self.operator, &self.stage] {
            let private = canonicalize(p)?;
            if private.starts_with(&exposed) || exposed.starts_with(&private) {
                return Err("public root overlaps private storage".into());
            }
        }
        let db = canonicalize(&self.database)?;
        for p in [&self.public, &self.stage, &self.ram, &self.versions] {
            if db.starts_with(canonicalize(p)?) {
                return Err("database must be outside all publication roots".into());
            }
        }
        Ok(())
    }
}
