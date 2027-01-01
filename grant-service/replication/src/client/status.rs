use super::*;

/// The error with its causes, which say what kind of failure it is.
fn reason(e: reqwest::Error) -> String {
    let (mut text, mut next) = (e.to_string(), std::error::Error::source(&e));
    while let Some(cause) = next {
        text = format!("{text}: {cause}");
        next = cause.source();
    }
    text
}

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
            wait: h.role == Role::Replica,
        };
        let status: Status = self
            .http
            .get(format!("{}/status", peer.url))
            .query(&seen)
            .bearer_auth(&shared.config.secret)
            .timeout(Duration::from_secs(10))
            .send()
            .and_then(|r| r.error_for_status()?.json())
            // It holds the position, so a lasting problem would look new.
            .map_err(|e| reason(e.without_url()))?;
        if status.name != peer.name {
            return Err(format!("{} answered as {}", peer.name, status.name).into());
        }
        // The answer counts even if a full disk keeps it from being recorded.
        let _ = store::saw(&conn, &peer.name, status.role, status.term, status.sequence);
        Ok(status)
    }

    /// Every host that answers, and why the others did not.
    pub fn all(&self, shared: &Shared) -> (Vec<(Peer, Status)>, Vec<String>) {
        let (mut out, mut failed) = (vec![], vec![]);
        // At the same time, so that a host that hangs delays only itself.
        let answers: Vec<_> = std::thread::scope(|s| {
            let ask = |peer| s.spawn(move || self.status(shared, peer).map_err(|e| e.to_string()));
            let asked: Vec<_> = shared.config.peers.iter().map(ask).collect();
            asked.into_iter().map(|a| a.join()).collect()
        });
        for (peer, answer) in shared.config.peers.iter().zip(answers) {
            match answer.unwrap_or_else(|_| Err("panicked".into())) {
                Ok(status) => out.push((peer.clone(), status)),
                Err(e) => failed.push(format!("{}: {e}", peer.name)),
            }
        }
        (out, failed)
    }
}
