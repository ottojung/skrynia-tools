//! Grant CLI dispatch: transport outcome to exit code and output.
use super::build::build;
use skrynia_tools::grant::{Failure, Transport, send};
use std::collections::BTreeMap;

pub enum Output {
    Text(String),
    Saved {
        path: String,
        bytes: Vec<u8>,
        note: String,
    },
}

pub fn dispatch(
    t: &dyn Transport,
    endpoint: &str,
    program: &str,
    op: &str,
    args: &BTreeMap<String, String>,
    body: Vec<u8>,
) -> (i32, Output) {
    if op == "install-web-admin" {
        return super::install::run(t, endpoint, program, args);
    }
    let built = match build(op, args, body) {
        Err(e) => return (3, Output::Text(format!("invalid input: {e}"))),
        Ok(v) => v,
    };
    let (header, payload, saved) = built;
    match send(t, endpoint, program, Ok((header, payload))) {
        Ok((result, data)) => match saved {
            Some(path) => (
                0,
                Output::Saved {
                    path,
                    bytes: data,
                    note: result.to_string(),
                },
            ),
            None => (0, Output::Text(result.to_string())),
        },
        Err(Failure::Denied(_, name)) => (1, Output::Text(format!("denied: {name}"))),
        Err(Failure::Unknown(what)) => (2, Output::Text(format!("unknown outcome: {what}"))),
    }
}
