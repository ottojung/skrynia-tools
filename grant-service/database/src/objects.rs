use super::*;
use crate::authority::{capacity_user, require_key};
use skrynia_grant_model::Error as D;

/// A committed metadata row selects an immutable private file by version.
/// The caller must durably stage that file before submitting a write batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectVersion {
    pub bytes: u64,
    pub sha256: String,
    pub version: String,
}
fn validate_version(value: &ObjectVersion) -> Result<()> {
    if value.bytes > 10_000_000_000 || !hash(&value.sha256) || !identifier(&value.version) {
        return Err(D::InvalidState.into());
    }
    Ok(())
}
fn parents(key: &str) -> impl Iterator<Item = &str> {
    key.match_indices('/').map(|(i, _)| &key[..i])
}
fn matching_scopes(key: &str) -> Vec<Cell> {
    let mut scopes = vec![cell("*"), cell(key)];
    for i in 1..=key.len() {
        scopes.push(cell(format!("{}*", &key[..i])));
    }
    scopes
}
fn require_create_target(p: &mut Plan, key: &str) {
    p.require(
        "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM objects WHERE key=?1)",
        vec![cell(key)],
        D::ObjectExists,
    );
    p.require(
        "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM directories WHERE key=?1)",
        vec![cell(key)],
        D::PathConflict,
    );
    for parent in parents(key) {
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM objects WHERE key=?1)",
            vec![cell(parent)],
            D::PathConflict,
        );
    }
}
fn require_current(p: &mut Plan, key: &str, expected: Option<&str>) {
    if expected.is_some_and(|h| !hash(h)) {
        p.require("SELECT 1 WHERE 0", vec![], D::InvalidPrecondition);
    }
    p.require(
        "SELECT 1 FROM objects WHERE key=?1",
        vec![cell(key)],
        D::ObjectMissing,
    );
    if let Some(expected) = expected {
        p.require(
            "SELECT 1 FROM objects WHERE key=?1 AND sha256=?2",
            vec![cell(key), cell(expected)],
            D::ContentMismatch,
        );
    }
}
fn read_row(row: &[Cell]) -> Result<ObjectVersion> {
    let v = ObjectVersion {
        bytes: number(&row[0])?,
        sha256: text(&row[1])?,
        version: text(&row[2])?,
    };
    validate_version(&v)?;
    Ok(v)
}
fn enqueue(p: &mut Plan, key: &str, event: i64) {
    // Index exact and prefix subscription scopes rather than scanning all
    // subscriptions. Pending generations coalesce; existing backoff stays.
    let mut params = vec![Cell::Integer(event)];
    params.extend(matching_scopes(key));
    let slots = (2..=params.len())
        .map(|n| format!("?{n}"))
        .collect::<Vec<_>>()
        .join(",");
    let matches = format!("s.events&?1<>0 AND s.scope IN ({slots})");
    p.require(
        &format!(
            "SELECT 1 FROM push_config WHERE singleton=1
        AND (SELECT count(*) FROM outbox)+(SELECT count(*) FROM subscriptions s
        WHERE {matches} AND NOT EXISTS(SELECT 1 FROM outbox WHERE subscription=s.id))<=max_outbox"
        ),
        params.clone(),
        Error::OutboxFull,
    );
    p.add(
        &format!(
            "UPDATE push_config SET generation=generation+1 WHERE singleton=1
        AND EXISTS(SELECT 1 FROM subscriptions s WHERE {matches})"
        ),
        params.clone(),
    );
    p.add(
        &format!(
            "INSERT INTO outbox(subscription,generation,attempts,next_at)
        SELECT s.id,(SELECT generation FROM push_config WHERE singleton=1),0,0
        FROM subscriptions s WHERE {matches}
        ON CONFLICT(subscription) DO UPDATE SET generation=excluded.generation"
        ),
        params,
    );
}

impl<E: Executor> Metadata<E> {
    pub fn head(&self, key: &str) -> Result<ObjectVersion> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        p.require(
            "SELECT 1 FROM objects WHERE key=?1",
            vec![cell(key)],
            D::ObjectMissing,
        );
        let i = p.add(
            "SELECT bytes,sha256,version FROM objects WHERE key=?1",
            vec![cell(key)],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[i].rows.as_slice() else {
            return Err(Error::Database);
        };
        read_row(row)
    }

    /// Reject already unauthorized or impossible uploads before staging bytes.
    /// This read-only check reserves nothing: the final write transaction
    /// must repeat all authority, precondition and quota checks.
    pub fn preflight_upload(
        &self,
        token: &str,
        key: &str,
        modify: Option<Option<&str>>,
    ) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Read);
        match modify {
            None => {
                require_key(&mut p, &token, key, Operation::Create);
                require_create_target(&mut p, key);
                capacity_user(&mut p, &token, 512, 1);
            }
            Some(expected) => {
                require_key(&mut p, &token, key, Operation::Modify);
                require_current(&mut p, key, expected);
            }
        }
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn create(&self, token: &str, key: &str, value: &ObjectVersion) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &token, key, Operation::Create);
        require_create_target(&mut p, key);
        if validate_version(value).is_err() {
            p.require("SELECT 1 WHERE 0", vec![], D::InvalidState);
            p.run(&self.executor)?;
            return Err(Error::Database);
        }
        crate::versions::consume(&mut p, &value.version, value.bytes);
        capacity_user(&mut p, &token, value.bytes as i64 + 512, 1);
        for parent in parents(key) {
            p.add(
                "INSERT INTO directories VALUES(?1) ON CONFLICT(key) DO NOTHING",
                vec![cell(parent)],
            );
        }
        p.change(
            "INSERT INTO objects VALUES(?1,?2,?3,?4)",
            vec![
                cell(key),
                Cell::Integer(value.bytes as i64),
                cell(&value.sha256),
                cell(&value.version),
            ],
            D::ObjectExists,
        );
        enqueue(&mut p, key, 1);
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn modify(
        &self,
        token: &str,
        key: &str,
        expected: Option<&str>,
        value: &ObjectVersion,
    ) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &token, key, Operation::Modify);
        require_current(&mut p, key, expected);
        if validate_version(value).is_err() {
            p.require("SELECT 1 WHERE 0", vec![], D::InvalidState);
            p.run(&self.executor)?;
            return Err(Error::Database);
        }
        crate::versions::consume(&mut p, &value.version, value.bytes);
        p.require("SELECT 1 WHERE NOT EXISTS(
            SELECT 1 FROM credentials c JOIN grant_ancestors a ON a.descendant=c.grant_id
            JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id
            WHERE c.kind='user' AND c.hash=?1
            AND (u.bytes+?3-(SELECT bytes FROM objects WHERE key=?2)>g.max_bytes OR u.objects>g.max_objects))",
            vec![cell(&token),cell(key),Cell::Integer(value.bytes as i64)],D::QuotaExceeded);
        p.change(
            "UPDATE objects SET bytes=?2,sha256=?3,version=?4 WHERE key=?1",
            vec![
                cell(key),
                Cell::Integer(value.bytes as i64),
                cell(&value.sha256),
                cell(&value.version),
            ],
            D::ObjectMissing,
        );
        enqueue(&mut p, key, 2);
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn delete(&self, token: &str, key: &str, expected: Option<&str>) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Delete);
        require_current(&mut p, key, expected);
        p.change(
            "DELETE FROM objects WHERE key=?1",
            vec![cell(key)],
            D::ObjectMissing,
        );
        enqueue(&mut p, key, 4);
        p.run(&self.executor)?;
        Ok(())
    }

    /// Read-only selection of the explicitly authorized immutable version.
    /// The publication adapter still needs same-key synchronization around
    /// its external effect; selection alone does not publish anything.
    pub fn select_publication(
        &self,
        token: &str,
        key: &str,
        expected: &str,
    ) -> Result<ObjectVersion> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        require_current(&mut p, key, Some(expected));
        let i = p.add(
            "SELECT bytes,sha256,version FROM objects WHERE key=?1",
            vec![cell(key)],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[i].rows.as_slice() else {
            return Err(Error::Database);
        };
        read_row(row)
    }

    pub fn authorize_unpublish(&self, token: &str, key: &str) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        p.run(&self.executor)?;
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl Metadata<Guest> {
    pub fn publish(&self, token: &str, key: &str, expected: &str) -> Result<()> {
        use skrynia_sqlite_provider::PublicationAction;
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        require_current(&mut p, key, Some(expected));
        let source_step = p.add("SELECT version FROM objects WHERE key=?1", vec![cell(key)]);
        p.run_publication(key, PublicationAction::Publish { source_step })?;
        Ok(())
    }

    pub fn unpublish(&self, token: &str, key: &str) -> Result<()> {
        use skrynia_sqlite_provider::PublicationAction;
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        p.run_publication(key, PublicationAction::Unpublish)?;
        Ok(())
    }
}
