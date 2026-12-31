use super::{link::OVERTAKEN, *};

impl Metadata<Guest> {
    pub fn publish(&self, token: &str, key: &str, expected: &str) -> Result<()> {
        let own = self.begin_publish(token, key, expected)?;
        match until_settled(|| self.link(key)) {
            // There was no version to refuse. By now there may be another.
            Err(OVERTAKEN) => Err(REFUSED),
            Err(Error::Push(e)) => {
                if let Some(v) = self.publication(key)? {
                    self.refuse_publication(key, &v.version, own)?;
                }
                Err(Error::Push(e))
            }
            other => other,
        }
    }

    pub fn unpublish(&self, token: &str, key: &str) -> Result<()> {
        self.begin_unpublish(token, key)?;
        until_settled(|| self.unlink(key)).map_err(|e| match e {
            OVERTAKEN => REFUSED,
            e => e,
        })
    }
}

/// While a newer request for the key is pending, its refusal would also undo
/// this one. So this one is confirmed only when it has settled the newer one
/// too, or found it settled. If the provider refuses the newer one here, the
/// outcome is unknown: its own caller may still succeed.
fn until_settled(link: impl Fn() -> Result<bool>) -> Result<()> {
    let mut settled = link()?;
    for _ in 0..16 {
        if settled {
            return Ok(());
        }
        settled = link().map_err(|e| match e {
            OVERTAKEN => e,
            _ => Error::Database,
        })?;
    }
    Err(Error::Database)
}
