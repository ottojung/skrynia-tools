use super::*;
use skrynia_grant_push::PushConfig;

impl Host {
    fn empty(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let [versions, public, stage] = ["versions", "public", "stage"].map(|d| {
            let path = dir.path().join(d);
            fs::create_dir(&path).unwrap();
            path
        });
        let metadata = Metadata::new(Database::initialize(&dir.path().join("grant.db")).unwrap());
        metadata.initialize().unwrap();
        let links = State {
            roots: roots::open_publication(&versions, &public, &stage).unwrap(),
            lock: Default::default(),
        };
        Self {
            name: name.into(),
            dir,
            metadata,
            links,
            token: String::new(),
        }
    }

    pub fn leader(name: &str) -> Self {
        let mut h = Self::empty(name);
        let mut e = Entropy(7);
        let m = &h.metadata;
        let root = m.startup(&mut e).unwrap().unwrap();
        m.startup_push(PushConfig::default(), &mut e).unwrap();
        let user = m.issue(&root.id, &root.issuer_token, &mut e).unwrap();
        h.token = user.user_token;
        h
    }

    pub fn replica(name: &str, of: &Host) -> Self {
        let mut h = Self::empty(name);
        store::make_replica(&h.conn()).unwrap();
        h.token = of.token.clone();
        h
    }
}
