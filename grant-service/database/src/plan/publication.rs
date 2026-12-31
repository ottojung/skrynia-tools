use super::{NoReply, Plan, Result, Rows};
use skrynia_sqlite_provider::{PublicationAction, PublicationBatch, publish};

impl Plan {
    pub fn run_publication(
        self,
        destination: &str,
        action: PublicationAction,
    ) -> Result<Vec<Rows>> {
        self.run_with(|batch, capacity| {
            let batch = PublicationBatch {
                batch,
                destination,
                action,
            };
            publish(&batch, capacity).map_err(|_| NoReply)
        })
    }
}
