use super::*;

pub(super) fn insert_issuer(p: &mut Plan, id: &str, token: &str, root_token: Cell) {
    p.change(
        "INSERT INTO credentials VALUES(?1,?1,'issuer',?2,?3)",
        vec![cell(id), cell(digest(token.as_bytes())), root_token],
        D::RandomFailed,
    );
}

pub(super) fn insert_child(p: &mut Plan, token: &str, id: &str, spec: &GrantSpec, bits: i64) {
    p.change(
        &format!("INSERT INTO grants SELECT ?2,g.id,?3,?4,?5,?6 {USER}"),
        vec![
            cell(token),
            cell(id),
            cell(&spec.locations),
            Cell::Integer(bits),
            Cell::Integer(spec.max_bytes as i64),
            Cell::Integer(spec.max_objects as i64),
        ],
        D::RandomFailed,
    );
}
