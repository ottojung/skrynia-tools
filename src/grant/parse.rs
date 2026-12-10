//! Minimal grant CLI arguments; parsing is pure and fully testable.
use super::valid;
use std::collections::BTreeMap;

const BAD: &str =
    "endpoint must be https or exact loopback http without query, fragment or credentials";

pub struct Invocation {
    pub op: String,
    pub flags: BTreeMap<String, String>,
}

pub fn parse(argv: &[String]) -> Result<Invocation, String> {
    let mut flags = BTreeMap::new();
    let mut positional: Vec<String> = Vec::new();
    let mut rest = argv.iter().peekable();
    while let Some(arg) = rest.next() {
        if let Some(name) = arg.strip_prefix("--") {
            let value = rest.next().ok_or(format!("flag --{name} needs a value"))?;
            flags.insert(name.to_string(), value.clone());
        } else {
            positional.push(arg.clone());
        }
    }
    let [op] = positional.as_slice() else {
        return Err("usage: skrynia-grant-cli OP [--endpoint U --program-id H ...]".into());
    };
    Ok(Invocation {
        op: op.clone(),
        flags,
    })
}

pub fn flag(inv: &Invocation, name: &str) -> Result<String, String> {
    inv.flags
        .get(name)
        .cloned()
        .ok_or(format!("--{name} is required"))
}

pub fn target(inv: &Invocation) -> Result<(String, String), String> {
    let endpoint = flag(inv, "endpoint")?;
    let program = flag(inv, "program-id")?;
    let url = reqwest::Url::parse(&endpoint).map_err(|_| "invalid endpoint".to_string())?;
    if !allowed(&url) {
        return Err(BAD.into());
    }
    valid::sha256(&program).map_err(|e| e.to_string())?;
    Ok((endpoint, program))
}

fn allowed(url: &reqwest::Url) -> bool {
    let clean = url.query().is_none() && url.fragment().is_none();
    let clean = clean && url.username().is_empty() && url.password().is_none();
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    clean && (url.scheme() == "https" || (url.scheme() == "http" && local))
}
