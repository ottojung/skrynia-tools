use super::*;

mod check;
mod late;
mod nested;
mod objects;

/// Overlapping grants of the root user and objects in several of them.
fn populated() -> (Twin, String) {
    let mut t = Twin::new();
    let token = t.f.user.user_token.clone();
    for locations in [
        "antonina/*",
        "antonina/issue*",
        "antonina/issue_1",
        "antonina/Issue*",
        "",
    ] {
        let g = t.grant(&token, spec(locations, 20_000, 20));
        let u = t.issue(&g);
        t.grants.push((g.id, u.user_token));
    }
    t.check();
    for (i, key) in [
        "antonina/issue_1",
        "antonina/issue_2",
        "antonina/Issue_1",
        "other/key",
    ]
    .iter()
    .enumerate()
    {
        let value = format!("value {i}");
        let m = &t.f.metadata;
        t.state.create(&token, key, value.as_bytes()).unwrap();
        m.create(&token, key, &version(m, value.as_bytes()))
            .unwrap();
        t.check();
    }
    (t, token)
}
