use super::*;

impl<E: Executor> Metadata<E> {
    pub fn delegate(
        &self,
        token: &str,
        spec: GrantSpec,
        random: &mut impl Random,
    ) -> Result<IssuedGrant> {
        // Keep the specification's error priority: authenticate and check
        // delegate before validating subordinate scope/operations/limits.
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Write);
        require_user(&mut p, &token, Operation::Delegate);
        if !valid_scope(&spec.locations) {
            return p.deny(&self.executor, D::InvalidLocations);
        }
        require_scope(&mut p, &token, &spec.locations);
        let bits = match mask(&spec.operations) {
            Ok(bits) => bits,
            Err(e) => return p.deny(&self.executor, e),
        };
        p.require(
            &format!("SELECT 1 {USER} AND g.operations&?2=?2"),
            vec![cell(&token), Cell::Integer(bits)],
            D::ForbiddenOperation,
        );
        if !finite(spec.max_bytes) || !finite(spec.max_objects) {
            return p.deny(&self.executor, D::InvalidLimits);
        }
        capacity_user(&mut p, &token, 2048, 0);
        let (id, issuer_token) = identity(random)?;
        scope(&mut p, &spec.locations);
        insert_child(&mut p, &token, &id, &spec, bits);
        insert_issuer(&mut p, &id, &issuer_token, Cell::Null);
        p.run(&self.executor)?;
        Ok(IssuedGrant {
            id,
            issuer_token,
            locations: spec.locations,
            operations: spec.operations,
            max_bytes: Some(spec.max_bytes),
            max_objects: Some(spec.max_objects),
        })
    }
}
