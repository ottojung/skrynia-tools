use super::*;
use skrynia_grant_push::PushConfig;

impl Host {
    fn empty(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for d in ["versions", "public", "stage"] {
            fs::create_dir(dir.path().join(d)).unwrap();
        }
        let h = Self::opened(name, dir, "");
        h.metadata.initialize().unwrap();
        h
    }
    pub(super) fn opened(name: &str, dir: tempfile::TempDir, token: &str) -> Self {
        let path = |d: &str| dir.path().join(d);
        let roots = roots::open_publication(&path("versions"), &path("public"), &path("stage"));
        Self {
            name: name.into(),
            metadata: Metadata::new(Database::initialize(&path("grant.db")).unwrap()),
            links: State {
                roots: roots.unwrap(),
                lock: Default::default(),
            },
            token: token.into(),
            dir,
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
