use super::*;
use reqwest::StatusCode;
use std::fs::File;

impl Peers {
    /// Returns None when this host already had everything.
    pub fn copy(&self, shared: &Shared, peer: &Peer, leader: &Status) -> Result<Option<Header>> {
        let mut conn = store::open(&shared.database)?;
        let req = apply::request(&conn, &shared.config.name, leader.term, &leader.terms)?;
        let Some(mut file) = self.batch(shared, peer, &req)? else {
            return Ok(None);
        };
        let get = |w: &Wanted, to: &mut File| self.file(shared, peer, w, to);
        apply::fetch(&conn, &mut file, &shared.versions, &shared.stage, get)?;
        apply::install(&mut conn, &mut file, &req).map(Some)
    }

    fn batch(&self, shared: &Shared, peer: &Peer, req: &Request) -> Result<Option<File>> {
        let mut response = self
            .http
            .post(format!("{}/batch", peer.url))
            .bearer_auth(&shared.config.secret)
            .json(req)
            .timeout(sending(req))
            .send()?;
        match response.status() {
            StatusCode::NO_CONTENT => return Ok(None),
            StatusCode::OK => (),
            code => return Err(format!("{code}: {}", response.text().unwrap_or_default()).into()),
        }
        let dir = shared.database.parent().ok_or("invalid database path")?;
        let mut file = tempfile::tempfile_in(dir)?;
        response.copy_to(&mut file)?;
        batch::begins(&mut file).map(|some| some.then_some(file))
    }

    fn file(&self, shared: &Shared, peer: &Peer, w: &Wanted, to: &mut File) -> Result<()> {
        let from = self
            .http
            .get(format!("{}/files/{}", peer.url, w.version))
            .header(NAME, &shared.config.name)
            .bearer_auth(&shared.config.secret)
            .send()?
            .error_for_status()?;
        apply::verified(from, w, to)
    }
}

/// The time limit also covers sending the request, at 10 kB/s or more.
fn sending(req: &Request) -> Duration {
    let bytes: usize = req.keys.iter().map(|(t, k)| t.len() + k.len() + 8).sum();
    Duration::from_secs(60 + bytes as u64 / 10_000)
}
