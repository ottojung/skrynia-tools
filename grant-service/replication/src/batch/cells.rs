use super::*;
use rusqlite::{
    OptionalExtension, Row, params_from_iter,
    types::{Value as Sql, ValueRef},
};

pub fn sql(v: &Value) -> Result<Sql> {
    Ok(match v {
        Value::Null => Sql::Null,
        Value::String(s) => Sql::Text(s.clone()),
        Value::Number(n) => Sql::Integer(n.as_i64().ok_or("invalid number")?),
        _ => return Err("invalid cell".into()),
    })
}

pub(super) fn cells(row: &Row<'_>, n: usize) -> Result<Vec<Value>> {
    (0..n)
        .map(|i| {
            Ok(match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => n.into(),
                ValueRef::Text(s) => std::str::from_utf8(s)?.into(),
                _ => return Err("unexpected column type".into()),
            })
        })
        .collect()
}

pub fn read(conn: &Connection, t: &Table, key: &str) -> Result<Option<Vec<Value>>> {
    let mut s = conn.prepare_cached(&format!(
        "SELECT {} FROM {} WHERE {}",
        t.columns.join(","),
        t.name,
        filter(t)
    ))?;
    s.query_row(params_from_iter(key_values(t, key)?), |r| {
        Ok(cells(r, t.columns.len()))
    })
    .optional()?
    .transpose()
}
