use super::*;

mod open;
mod send;

pub(super) fn get(db: &Metadata<Guest>, key: &str, output: i32) -> Result<(), i32> {
    match open::open(db, key)? {
        Ok((v, f)) => send::send(&v, f, output),
        Err(e) => deny(output, e),
    }
}
