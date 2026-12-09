//! CLI value helpers: credentials stay distinct, limits stay numeric.
use skrynia_tools::grant::{IssuerToken, Operation, UserToken};
use std::collections::BTreeMap;

pub fn need(a: &BTreeMap<String, String>, name: &str) -> anyhow::Result<String> {
    a.get(name)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("--{name} is required"))
}

pub fn user(a: &BTreeMap<String, String>) -> anyhow::Result<UserToken> {
    UserToken::new(&need(a, "token")?)
}

pub fn issuer(a: &BTreeMap<String, String>) -> anyhow::Result<IssuerToken> {
    IssuerToken::new(&need(a, "issuer")?)
}

pub fn ops(a: &BTreeMap<String, String>) -> anyhow::Result<Vec<Operation>> {
    need(a, "operations")?
        .split(',')
        .map(|s| Operation::parse(s.trim()))
        .collect()
}

pub fn num(a: &BTreeMap<String, String>, name: &str) -> anyhow::Result<u64> {
    need(a, name)?
        .parse()
        .map_err(|_| anyhow::anyhow!("--{name} must be a number"))
}

pub fn opt(a: &BTreeMap<String, String>, name: &str) -> Option<String> {
    a.get(name).cloned()
}

pub fn opt_num(a: &BTreeMap<String, String>, name: &str) -> anyhow::Result<Option<usize>> {
    a.get(name)
        .map(|v| {
            v.parse()
                .map_err(|_| anyhow::anyhow!("--{name} must be a number"))
        })
        .transpose()
}

pub fn resolve(flags: &mut BTreeMap<String, String>) -> Result<Vec<u8>, String> {
    for name in ["token", "issuer"] {
        if let Some(path) = flags.remove(&format!("{name}-file")) {
            let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            flags.insert(name.into(), raw.trim().to_string());
        }
    }
    match flags.get("file") {
        Some(path) => super::push::read_bounded(std::path::Path::new(path)),
        None => Ok(Vec::new()),
    }
}
