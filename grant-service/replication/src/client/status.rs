use super::*;

impl Peers {
    pub fn status(&self, shared: &Shared, peer: &Peer) -> Result<Status> {
        let conn = store::open(&shared.database)?;
        let h = store::host(&conn)?;
        let seen = Seen {
            name: shared.config.name.clone(),
            role: h.role,
            term: h.term,
            sequence: h.sequence,
        };
        let status: Status = self
            .http
            .get(format!("{}/status", peer.url))
            .query(&seen)
            .bearer_auth(&shared.config.secret)
            .timeout(Duration::from_secs(10))
            .send()?
            .error_for_status()?
            .json()?;
        if status.name != peer.name {
            return Err(format!("{} answered as {}", peer.name, status.name).into());
        }
        store::saw(&conn, &peer.name, status.role, status.term, status.sequence)?;
        Ok(status)
    }

    /// Every host that answers. The flag says whether all of them did.
    pub fn all(&self, shared: &Shared) -> (Vec<(Peer, Status)>, bool) {
        let mut out = Vec::new();
        for peer in &shared.config.peers {
            if let Ok(status) = self.status(shared, peer) {
                out.push((peer.clone(), status));
            }
        }
        let complete = out.len() == shared.config.peers.len();
        (out, complete)
    }
}
