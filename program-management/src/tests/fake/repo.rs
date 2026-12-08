use super::Fake;
use crate::{Failure, ProgramId, Repository};
use sha2::{Digest, Sha256};
const ID: ProgramId = [9; 32];
const SECRET: [u8; 32] = [7; 32];
impl Repository for Fake {
    fn verifier(&self) -> Result<Option<[u8; 32]>, Failure> {
        Ok((!self.bad_verifier.get()).then(|| Sha256::digest(SECRET).into()))
    }
    fn try_lock(&self) -> Result<bool, Failure> {
        Ok(!self.locked.replace(true))
    }
    fn unlock(&self) -> Result<(), Failure> {
        self.locked.set(false);
        if self.fail_unlock.get() {
            Err(Failure::Uncertain)
        } else {
            Ok(())
        }
    }
    fn random_id(&self) -> Result<ProgramId, Failure> {
        Ok(ID)
    }
    fn exists(&self, id: &ProgramId) -> Result<bool, Failure> {
        Ok(self.files.borrow().contains_key(id))
    }
    fn invalidate(&self, _: &ProgramId) -> Result<(), Failure> {
        assert!(self.locked.get());
        self.events.borrow_mut().push("invalidate");
        if self.fail_invalidate.get() {
            Err(Failure::Uncertain)
        } else {
            Ok(())
        }
    }
    fn publish(&self, id: &ProgramId, bytes: &[u8]) -> Result<(), Failure> {
        assert!(self.locked.get());
        self.events.borrow_mut().push("publish");
        if self.fail_publish.get() {
            return Err(Failure::Uncertain);
        }
        self.files.borrow_mut().insert(*id, bytes.to_vec());
        Ok(())
    }
    fn delete(&self, id: &ProgramId) -> Result<(), Failure> {
        assert!(self.locked.get());
        self.events.borrow_mut().push("delete");
        self.files.borrow_mut().remove(id);
        Ok(())
    }
}
