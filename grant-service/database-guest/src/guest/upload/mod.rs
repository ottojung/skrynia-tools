use super::host::clock;
use super::*;

mod discard;
mod error;
mod receive;
mod stage;

use error::StageError;
use stage::Stage;

pub(super) struct Upload<'a> {
    pub(super) db: &'a Metadata<Guest>,
    pub(super) disk: &'a Disk,
    pub(super) output: i32,
    pub(super) token: &'a str,
    pub(super) key: &'a str,
    pub(super) modify: Option<Option<&'a str>>,
}

impl Upload<'_> {
    pub(super) fn run(&self, input: &mut InputReader) -> Result<(), i32> {
        let db = self.db;
        let allowed = db.preflight_upload(self.token, self.key, self.modify);
        if let Err(e) = allowed {
            return deny(self.output, e);
        }
        let version = match db.reserve_version(clock()?) {
            Ok(v) => v,
            Err(e) => return deny(self.output, e),
        };
        let v = match self.receive(input, &version)? {
            Ok(v) => v,
            Err(e) => return e.reply(self.output),
        };
        let result = match self.modify {
            None => db.create(self.token, self.key, &v),
            Some(expected) => db.modify(self.token, self.key, expected, &v),
        };
        match result {
            Ok(()) => reply(self.output, meta(&v)),
            Err(Error::Database) => Err(EIO), // unknown outcome; never unlink
            Err(e) => {
                let _ = self.discard(&version);
                deny(self.output, e)
            }
        }
    }
}
