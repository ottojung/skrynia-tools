use super::*;
use reqwest::StatusCode;
use std::fs::File;

/// Files fetched at once. Each takes a round trip to the leader and a sync.
const AT_ONCE: usize = 8;

impl Peers {
    /// Returns None when this host already had everything.
    pub fn copy(&self, shared: &Shared, peer: &Peer, leader: &Status) -> Result<Option<Header>> {
        let mut conn = store::open(&shared.database)?;
        let req = apply::request(&conn, &shared.config.name, leader.term, &leader.terms)?;
        let Some(mut file) = self.batch(shared, peer, &req)? else {
            return Ok(None);
        };
        let get = |w: &Wanted, to: &mut File| self.file(shared, peer, w, to);
        let dirs = [&*shared.versions, &*shared.stage];
        apply::fetch(&conn, &mut file, dirs, AT_ONCE, get)?;
        apply::install(&mut conn, &mut file, &req).map(Some)
    }

    fn batch(&self, shared: &Shared, peer: &Peer, req: &Request) -> Result<Option<File>> {
        // Sending the request counts as one read. Allow 10 kB/s for its keys.
        let bytes: usize = req.keys.iter().map(|(t, k)| t.len() + k.len() + 8).sum();
        let sending = Duration::from_secs(bytes as u64 / 10_000);
        let mut response = client(self.patience + sending)?
            .post(format!("{}/batch", peer.url))
            .bearer_auth(&shared.config.secret)
            .json(req)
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
