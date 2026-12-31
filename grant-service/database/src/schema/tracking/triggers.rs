use super::{TABLES, Table};

fn trigger(t: &Table, event: &str, row: &str, delta: i64) -> String {
    let key: Vec<_> = t.key.iter().map(|k| format!("{row}.{k}")).collect();
    let (name, key) = (t.name, key.join(","));
    format!(
        "CREATE TRIGGER track_{name}_{event} AFTER {event} ON {name} BEGIN
        UPDATE replication_state SET sequence=sequence+1,rows=rows+({delta}) WHERE singleton=1;
        INSERT INTO change_log VALUES('{name}',json_array({key}),(SELECT sequence FROM replication_state WHERE singleton=1))
        ON CONFLICT(tbl,key) DO UPDATE SET sequence=excluded.sequence;
        END"
    )
}

pub(crate) fn triggers() -> impl Iterator<Item = String> {
    TABLES.iter().flat_map(|t| {
        [
            trigger(t, "INSERT", "NEW", 1),
            trigger(t, "UPDATE", "NEW", 0),
            trigger(t, "DELETE", "OLD", -1),
        ]
    })
}
