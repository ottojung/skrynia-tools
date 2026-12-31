use super::{Arc, Database, Local, Metadata, Shared};
use skrynia_grant_replication::{Result, config::Limit, links, store};

pub(super) struct Upkeep {
    pub metadata: Metadata<Database>,
    pub local: Local,
    pub shared: Option<Arc<Shared>>,
    pub round: links::Round,
}

impl Upkeep {
    /// Finish public links and bound the change log.
    pub fn run(&mut self) -> Result<()> {
        let (links, public) = (&self.local.links, &self.local.public);
        links::settle(&self.metadata, links, public, 100, &mut self.round)?;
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
