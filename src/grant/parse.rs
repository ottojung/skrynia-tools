//! Minimal grant CLI arguments; parsing is pure and fully testable.
use super::valid;
use std::collections::BTreeMap;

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
            let value = rest
                .next()
                .ok_or_else(|| format!("flag --{name} needs a value"))?;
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
        .ok_or_else(|| format!("--{name} is required"))
}

pub fn target(inv: &Invocation) -> Result<(String, String), String> {
    let endpoint = flag(inv, "endpoint")?;
    let program = flag(inv, "program-id")?;
    let plain = ["http://localhost", "http://127.0.0.1", "http://[::1]"];
    let local = plain.iter().any(|base| endpoint.starts_with(base));
    if !(endpoint.starts_with("https://") || local)
        || endpoint.contains('?')
        || endpoint.contains('#')
    {
        return Err("endpoint must be https or loopback http without query or fragment".into());
    }
    valid::sha256(&program).map_err(|e| e.to_string())?;
    Ok((endpoint, program))
}
