use super::*;

/// The same operations applied to the database and to the reference model.
pub struct Twin {
    pub f: Fixture,
    pub state: State,
    random: Entropy,
    pub grants: Vec<(String, String)>,
}

impl Twin {
    pub fn new() -> Self {
        let f = Fixture::new();
        let mut state = State::default();
        let mut random = Entropy(42);
        let root = state.startup(&mut random).unwrap().unwrap();
        assert_eq!(root, f.root);
        let user = state.issue_credential(&root.id, &root.issuer_token, &mut random);
        assert_eq!(user.unwrap(), f.user);
        let grants = vec![(root.id, f.user.user_token.clone())];
        Self {
            f,
            state,
            random,
            grants,
        }
    }

    pub fn grant(&mut self, parent: &str, spec: GrantSpec) -> IssuedGrant {
        let g = self
            .state
            .create_grant(parent, spec.clone(), &mut self.random);
        let actual = self.f.metadata.delegate(parent, spec, &mut self.f.random);
        let g = g.unwrap();
        assert_eq!(actual.unwrap(), g);
        g
    }

    pub fn issue(&mut self, g: &IssuedGrant) -> IssuedCredential {
        let (id, issuer) = (&g.id, &g.issuer_token);
        let u = self.state.issue_credential(id, issuer, &mut self.random);
        let actual = self.f.metadata.issue(id, issuer, &mut self.f.random);
        let u = u.unwrap();
        assert_eq!(actual.unwrap(), u);
        u
    }
}
