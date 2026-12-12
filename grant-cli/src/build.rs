//! Grant CLI operation construction; one shared request per invocation.
use super::args::{issuer, need, num, ops, opt, opt_num, user};
use serde_json::Value;
use skrynia_tools::grant::{
    create, delegate, delete, get, head, inspect, issue_token, list, modify, publish, revoke_grant,
    revoke_token, unpublish,
};
use std::collections::BTreeMap;

pub(crate) type Triple = (Value, Vec<u8>, Option<String>);

pub fn build(op: &str, a: &BTreeMap<String, String>, body: Vec<u8>) -> anyhow::Result<Triple> {
    let one = |built: anyhow::Result<(Value, Vec<u8>)>| built.map(|(h, b)| (h, b, None));
    let expect = opt(a, "expect");
    let after = opt(a, "after");
    let usr = || user(a);
    let iss = || issuer(a);
    let loc = || need(a, "locations");
    let oper = || ops(a);
    let maxb = || num(a, "max-bytes");
    let maxn = || num(a, "max-objects");
    let limit = || opt_num(a, "limit");
    match op {
        "get" => {
            let key = need(a, "key")?;
            let out = need(a, "out")?;
            get(&key).map(|(h, b)| (h, b, Some(out)))
        }
        "head" => one(head(&need(a, "key")?)),
        "create" => one(create(&usr()?, &need(a, "key")?, &body)),
        "modify" => one(modify(&usr()?, &need(a, "key")?, expect.as_deref(), &body)),
        "delete" => one(delete(&usr()?, &need(a, "key")?, expect.as_deref())),
        "publish" => one(publish(&usr()?, &need(a, "key")?, &need(a, "expect")?)),
        "unpublish" => one(unpublish(&usr()?, &need(a, "key")?)),
        "list" => one(list(&usr()?, &loc()?, limit()?, after.as_deref())),
        "delegate" => one(delegate(&usr()?, &loc()?, &oper()?, maxb()?, maxn()?)),
        "inspect" => one(inspect(&usr()?, &need(a, "id")?)),
        "issue-token" => one(issue_token(&iss()?, &need(a, "id")?)),
        "revoke-token" => one(revoke_token(&iss()?, &need(a, "id")?, &need(a, "user")?)),
        "revoke-grant" => one(revoke_grant(&iss()?, &need(a, "id")?)),
        "vapid" | "subscribe" | "update-subscription" | "unsubscribe" => super::push::build(op, a),
        _ => anyhow::bail!("unknown operation: {op}"),
    }
}

#[cfg(test)]
mod tests {
    use super::build;
    use std::collections::BTreeMap;
    #[test]
    fn unknown_operations_are_usage_errors() {
        assert!(build("levitate", &BTreeMap::new(), vec![]).is_err());
    }
}
