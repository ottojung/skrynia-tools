use super::*;

/// Reserve and charge a new version for these bytes.
pub fn version(m: &Metadata<Database>, data: &[u8]) -> ObjectVersion {
    let version = m.reserve_version(0).unwrap();
    m.reserve_upload_bytes(&version, 0, data.len() as u64)
        .unwrap();
    ObjectVersion {
        bytes: data.len() as u64,
        sha256: digest(data),
        version,
    }
}

pub fn spec(locations: &str, max_bytes: u64, max_objects: u64) -> GrantSpec {
    GrantSpec {
        locations: locations.into(),
        operations: Operation::ALL.to_vec(),
        max_bytes,
        max_objects,
    }
}

/// Run plain SQL and return the rows of the first statement.
pub fn raw(db: &Database, mode: Mode, sqls: &[&str]) -> Vec<Vec<Cell>> {
    let statement = |sql: &&str| Statement {
        sql: (*sql).into(),
        params: vec![],
        expect_changes: None,
        expect_rows: None,
    };
    let statements = sqls.iter().map(statement).collect();
    match db.execute(&Batch { mode, statements }, 1024 * 1024) {
        Ok(Reply::Committed { mut results }) => results.remove(0).rows,
        other => panic!("{other:?}"),
    }
}
