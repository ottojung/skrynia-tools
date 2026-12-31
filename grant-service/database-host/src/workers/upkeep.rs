use super::{Arc, Database, Local, Metadata, Shared};
use skrynia_grant_replication::{Result, config::Limit, links, store};

pub(super) struct Upkeep {
    pub metadata: Metadata<Database>,
    pub local: Local,
    pub shared: Option<Arc<Shared>>,
}

impl Upkeep {
    /// Finish public links and bound the change log.
    pub fn run(&self) -> Result<()> {
        links::settle(&self.metadata, &self.local.links, &self.local.public, 100)?;
        let (peers, limit) = match &self.shared {
            None => (vec![], Limit::default()),
            Some(s) => {
                let names = s.config.peers.iter().map(|p| p.name.clone());
                (names.collect(), s.config.limit)
            }
        };
        for name in store::prune(&mut store::open(&self.local.path)?, &peers, limit)? {
            eprintln!("{name} is too far behind; it will need a full pass");
        }
        Ok(())
    }
}
