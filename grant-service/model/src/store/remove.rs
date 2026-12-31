use super::*;

impl State {
    pub fn delete(&mut self, token: &str, key: &str, expected: Option<&str>) -> Result<()> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        self.authorize(token, Operation::Delete, key)?;
        self.check_precondition(key, expected)?;
        self.objects.remove(key);
        Ok(())
    }

    /// Publishing is separate from writing. The stored digest pins the selected
    /// version without rereading object bytes. Withdrawal needs no live source.
    pub fn authorize_publication(
        &self,
        token: &str,
        key: &str,
        expected: Option<&str>,
    ) -> Result<()> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        self.authorize(token, Operation::Publish, key)?;
        if expected.is_some() {
            self.check_precondition(key, expected)?;
        }
        Ok(())
    }
}
