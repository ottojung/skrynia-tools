//! Publish only the grant admin page and its assets through ordinary grants.
//! No special backend: every file is a normal create or CAS modify.
use super::dispatch::Output;
use super::install_write::install_one;
use skrynia_tools::grant::{Transport, UserToken};
use std::collections::BTreeMap;
use std::path::Path;

const PREFIX: &str = "apps/admin";
const ASSETS: [(&str, &str); 6] = [
    ("grant.html", "index.html"),
    ("styles.css", "styles.css"),
    ("binary_transport.js", "binary_transport.js"),
    ("grant.js", "grant.js"),
    ("grant_install.js", "grant_install.js"),
    ("grant_admin.js", "grant_admin.js"),
];

fn digest(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(bytes))
}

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
    let mut lines = Vec::new();
    for (source, target) in ASSETS {
        let bytes = match super::push::read_bounded(&Path::new(dir).join(source)) {
            Ok(v) => v,
            Err(e) => return (3, Output::Text(format!("read {source}: {e}"))),
        };
        let key = format!("{PREFIX}/{target}");
        match install_one(t, endpoint, program, &token, &key, &bytes, &digest(&bytes)) {
            Ok(status) => lines.push(format!("{status} {key}")),
            Err((code, what)) => {
                lines.push(what);
                return (code, Output::Text(lines.join("\n")));
            }
        }
    }
    (0, Output::Text(lines.join("\n")))
}
