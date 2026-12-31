use super::*;
use serde_json::Value;

impl Host {
    /// One column of text for each row.
    pub fn texts(&self, sql: &str) -> Vec<String> {
        let conn = self.conn();
        let mut s = conn.prepare(sql).unwrap();
        let rows = s.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    }

    /// Every replicated row.
    pub fn dump(&self) -> Vec<(&str, Vec<Value>)> {
        let rows = |t: &skrynia_grant_database::tracking::Table| {
            let columns = t.columns.join(",");
            self.texts(&format!(
                "SELECT json_array({columns}) FROM {} ORDER BY 1",
                t.name
            ))
        };
        let parse = |row: String| serde_json::from_str(&row).unwrap();
        TABLES
            .iter()
            .map(|t| (t.name, rows(t).into_iter().map(parse).collect()))
            .collect()
    }

    pub fn public(&self) -> Vec<(String, Vec<u8>)> {
        let mut out = vec![];
        walk(&self.path("public"), "", &mut out);
        out.sort();
        out
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) {
    for e in fs::read_dir(dir).unwrap().map(|e| e.unwrap()) {
        let name = format!("{prefix}{}", e.file_name().to_str().unwrap());
        if e.path().is_dir() {
            walk(&e.path(), &format!("{name}/"), out);
        } else {
            out.push((name, fs::read(e.path()).unwrap()));
        }
    }
}
