use super::*;

impl Peers {
    /// Ask the host that hands over to give up its role for good. It refuses
    /// if the operator has called the switch off.
    pub fn claim(&self, shared: &Shared, peer: &Peer, given: &Status) -> Result<()> {
        let claim = Claim {
            name: shared.config.name.clone(),
            term: given.term,
            sequence: given.sequence,
        };
        self.http
            .post(format!("{}/claim", peer.url))
            .bearer_auth(&shared.config.secret)
            .json(&claim)
            .timeout(Duration::from_secs(10))
            .send()?
            .error_for_status()?;
        Ok(())
    }
}
