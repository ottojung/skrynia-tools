use super::*;

pub fn table(name: &str) -> Result<&'static Table> {
    TABLES
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| "unknown replicated table".into())
}

pub fn key_values(t: &Table, key: &str) -> Result<Vec<rusqlite::types::Value>> {
    let parts: Vec<Value> = serde_json::from_str(key)?;
    if parts.len() != t.key.len() {
        return Err("invalid row key".into());
    }
    parts.iter().map(sql).collect()
}

pub fn filter(t: &Table) -> String {
    t.key
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{k}=?{}", i + 1))
        .collect::<Vec<_>>()
        .join(" AND ")
}
