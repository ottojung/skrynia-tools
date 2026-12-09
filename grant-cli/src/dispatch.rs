//! Grant CLI dispatch: transport outcome to exit code and output.
use super::build::build;
use skrynia_tools::grant::{BodySource, Failure, Transport, send, send_stream};
use std::collections::BTreeMap;

pub enum Output {
    Text(String),
}

fn report(reply: Result<serde_json::Value, Failure>) -> (i32, Output) {
    match reply {
        Ok(result) => (0, Output::Text(result.to_string())),
        Err(Failure::Denied(_, name)) => (1, Output::Text(format!("denied: {name}"))),
        Err(Failure::Unknown(what)) => (2, Output::Text(format!("unknown outcome: {what}"))),
    }
}

pub fn dispatch(
    t: &dyn Transport,
    endpoint: &str,
    program: &str,
    op: &str,
    args: &BTreeMap<String, String>,
    file: Option<std::path::PathBuf>,
) -> (i32, Output) {
    if op == "install-web-admin" {
        return super::install::run(t, endpoint, program, args);
    }
    let (header, _, saved) = match build(op, args, Vec::new()) {
        Err(e) => return (3, Output::Text(format!("invalid input: {e}"))),
        Ok(v) => v,
    };
    if op == "get" {
        return report(send_stream(
            endpoint,
            program,
            &header,
            BodySource::Empty,
            saved.as_deref(),
        ));
    }
    if file.is_some() && matches!(op, "create" | "modify") {
        let body = file.map_or(BodySource::Empty, BodySource::File);
        return report(send_stream(
            endpoint,
            program,
            &header,
            body,
            saved.as_deref(),
        ));
    }
    report(send(t, endpoint, program, Ok((header, Vec::new()))).map(|(result, _)| result))
}
