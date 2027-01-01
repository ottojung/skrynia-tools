use super::*;
use std::collections::BTreeMap;

mod file;
use file::problem;

/// Every version that a row names: length, digest and one of the rows.
type Files = BTreeMap<String, (u64, String, String)>;
const ALL: &str = "SELECT version,bytes,sha256,'object '||key FROM objects
    UNION ALL SELECT version,bytes,sha256,'publication '||key FROM publications";

fn named(conn: &rusqlite::Connection) -> rusqlite::Result<Files> {
    let mut all = conn.prepare(ALL)?;
    all.query_map([], |r| {
        let bytes: i64 = r.get(1)?;
        Ok((r.get(0)?, (bytes as u64, r.get(2)?, r.get(3)?)))
    })?
    .collect()
}

/// Read every file that the database names. Changes nothing. Works beside a
/// running provider, whichever role it has.
pub fn verify(db: &Path) -> Outcome {
    let user = std::env::var_os("SKRYNIA_USER_DIR").ok_or("SKRYNIA_USER_DIR is required")?;
    let versions = Path::new(&user).join("grant-service/versions");
    let conn = store::open(db).map_err(|e| e.to_string())?;
    let all = named(&conn)?;
    let mut bad = Vec::new();
    for (version, (bytes, sha256, row)) in &all {
        if let Some(why) = problem(&versions.join(version), *bytes, sha256) {
            bad.push((version, row, why));
        }
    }
    // A file may have been replaced and deleted since the list was made.
    let now = named(&conn)?;
    bad.retain(|(version, ..)| now.contains_key(*version));
    for (version, row, why) in &bad {
        println!("{row}, file {version}: {why}");
    }
    println!("{} files read", all.len());
    if bad.is_empty() {
        return Ok(());
    }
    Err(format!("{} files are damaged or missing", bad.len()).into())
}
