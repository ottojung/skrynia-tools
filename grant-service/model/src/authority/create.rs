use super::*;

impl State {
    pub fn create_grant(
        &mut self,
        token: &str,
        spec: GrantSpec,
        random: &mut impl Random,
    ) -> Result<IssuedGrant> {
        let parent = self.user(token)?;
        if !parent.operations.contains(&Operation::Delegate) {
            return Err(Error::ForbiddenOperation);
        }
        let locations = spec.locations;
        if !valid_scope(&locations) {
            return Err(Error::InvalidLocations);
        }
        if !subset(&locations, &parent.locations) {
            return Err(Error::OutsideScope);
        }
        let operations = spec.operations;
        if !unique_ops(&operations) {
            return Err(Error::InvalidOperations);
        }
        if operations.iter().any(|op| !parent.operations.contains(op)) {
            return Err(Error::ForbiddenOperation);
        }
        if !finite_limits(spec.max_bytes, spec.max_objects) {
            return Err(Error::InvalidLimits);
        }
        self.check_capacity(&parent.id, 2048, 0)?;
        let (id, issuer) = self.new_credential(random)?;
        let g = Grant {
            id: id.clone(),
            parent: Some(parent.id.clone()),
            locations,
            operations,
            max_bytes: Some(spec.max_bytes),
            max_objects: Some(spec.max_objects),
            issuer_hash: digest(issuer.as_bytes()),
            root_issuer_token: None,
            credentials: Vec::new(),
        };
        let reply = g.issued(issuer);
        self.grants.insert(id, g);
        Ok(reply)
    }
}
