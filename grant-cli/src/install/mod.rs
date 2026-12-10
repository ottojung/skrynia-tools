//! Install one immutable admin release and activate it over ordinary grants.
mod assets;
mod bundle;
mod hash;
mod publish;
use super::dispatch::Output;
use super::install_write::Writer;
use bundle::Bundle;
use skrynia_tools::grant::{Transport, UserToken};
use std::{collections::BTreeMap, path::Path};

pub fn run(
    t: &dyn Transport,
    endpoint: &str,
    program: &str,
    args: &BTreeMap<String, String>,
) -> (i32, Output) {
    let Some(dir) = args.get("assets") else {
        return (3, Output::Text("--assets is required".into()));
    };
    let Some(token) = args.get("token").and_then(|v| UserToken::new(v).ok()) else {
        return (
            3,
            Output::Text("--token or --token-file is required".into()),
        );
    };
    let bundle = match Bundle::read(Path::new(dir)) {
        Ok(v) => v,
        Err(e) => return (3, Output::Text(e)),
    };
    let writer = Writer {
        t,
        endpoint,
        program,
        token: &token,
    };
    match publish::install(&writer, &bundle) {
        Ok(status) => (
            0,
            Output::Text(format!(
                "release {}\n{status} apps/admin/active.json",
                bundle.release
            )),
        ),
        Err((code, what)) => (code, Output::Text(what)),
    }
}
