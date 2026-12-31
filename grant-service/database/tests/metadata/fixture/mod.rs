use super::*;

mod entropy;
mod raw;
mod twin;
pub use entropy::Entropy;
pub use raw::*;
pub use twin::Twin;

pub struct Fixture {
    pub dir: tempfile::TempDir,
    pub db: Database,
    pub metadata: Metadata<Database>,
    pub root: IssuedGrant,
    pub user: IssuedCredential,
    pub random: Entropy,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::initialize(&dir.path().join("grant.db")).unwrap();
        let metadata = Metadata::new(db.clone());
        metadata.initialize().unwrap();
        let mut random = Entropy(42);
        let root = metadata.startup(&mut random).unwrap().unwrap();
        let user = metadata
            .issue(&root.id, &root.issuer_token, &mut random)
            .unwrap();
        Self {
            dir,
            db,
            metadata,
            root,
            user,
            random,
        }
    }

    /// A grant of the root user, with one user credential of its own.
    pub fn child(&mut self, spec: GrantSpec) -> (IssuedGrant, String) {
        let m = &self.metadata;
        let token = &self.user.user_token;
        let g = m.delegate(token, spec, &mut self.random).unwrap();
        let user = m.issue(&g.id, &g.issuer_token, &mut self.random).unwrap();
        (g, user.user_token)
    }
}
