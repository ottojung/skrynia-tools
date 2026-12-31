use super::*;

impl Peers {
    pub fn status(&self, shared: &Shared, peer: &Peer) -> Result<Status> {
        let conn = store::open(&shared.database)?;
        let h = store::host(&conn)?;
        let seen = Seen {
            name: shared.config.name.clone(),
            role: h.role,
            serving: h.serves(),
            term: h.term,
            sequence: h.sequence,
            terms: Seen::recent(&store::terms(&conn)?),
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

    /// Every host that answers, and why the others did not.
    pub fn all(&self, shared: &Shared) -> (Vec<(Peer, Status)>, Vec<String>) {
        let (mut out, mut failed) = (vec![], vec![]);
        for peer in &shared.config.peers {
            match self.status(shared, peer) {
                Ok(status) => out.push((peer.clone(), status)),
                Err(e) => failed.push(format!("{}: {e}", peer.name)),
            }
        }
        (out, failed)
    }
}
