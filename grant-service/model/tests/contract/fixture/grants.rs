use super::*;

impl Fixture {
    pub fn child(
        &mut self,
        parent: &str,
        scope: &str,
        ops: &[Operation],
        bytes: u64,
        count: u64,
    ) -> (IssuedGrant, IssuedCredential) {
        let grant = self
            .state
            .create_grant(
                parent,
                GrantSpec {
                    locations: scope.into(),
                    operations: ops.to_vec(),
                    max_bytes: bytes,
                    max_objects: count,
                },
                &mut self.random,
            )
            .unwrap();
        let token = self
            .state
            .issue_credential(&grant.id, &grant.issuer_token, &mut self.random)
            .unwrap();
        (grant, token)
    }

    pub fn root_child(
        &mut self,
        scope: &str,
        ops: &[Operation],
        bytes: u64,
        count: u64,
    ) -> (IssuedGrant, IssuedCredential) {
        self.child(&self.token.user_token.clone(), scope, ops, bytes, count)
    }
}

impl Fixture {
    pub fn usage(&self, grant: &IssuedGrant, token: &IssuedCredential) -> Usage {
        let view = self.state.inspect(&grant.id, &token.user_token);
        view.unwrap().usage
    }
}
