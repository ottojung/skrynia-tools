use super::*;
use skrynia_grant_model::Error as D;

pub(crate) const USER: &str =
    "FROM credentials c JOIN grants g ON g.id=c.grant_id WHERE c.kind='user' AND c.hash=?1";
pub(crate) const SCOPE_KEY: &str = "(g.scope<>'' AND (g.scope=?2 OR (substr(g.scope,-1)='*' AND substr(?2,1,length(g.scope)-1)=substr(g.scope,1,length(g.scope)-1))))";
pub(crate) const SCOPE_SUBSET: &str = "(?2='' OR g.scope=?2 OR (substr(g.scope,-1)='*' AND substr(?2,1,length(g.scope)-1)=substr(g.scope,1,length(g.scope)-1)))";

pub(crate) fn require_user(p: &mut Plan, token: &str, op: Operation) {
    p.require(
        &format!("SELECT 1 {USER}"),
        vec![cell(token)],
        D::InvalidUserToken,
    );
    p.require(
        &format!("SELECT 1 {USER} AND g.operations&?2<>0"),
        vec![cell(token), Cell::Integer(bit(op))],
        D::ForbiddenOperation,
    );
}
pub(crate) fn require_key(p: &mut Plan, token: &str, key: &str, op: Operation) {
    require_user(p, token, op);
    p.require(
        &format!("SELECT 1 {USER} AND {SCOPE_KEY}"),
        vec![cell(token), cell(key)],
        D::OutsideScope,
    );
}
fn require_issuer(p: &mut Plan, id: &str, token: &str) {
    p.require(
        "SELECT 1 FROM grants WHERE id=?1",
        vec![cell(id)],
        D::GrantMissing,
    );
    p.require(
        "SELECT 1 FROM credentials WHERE grant_id=?1 AND kind='issuer' AND hash=?2",
        vec![cell(id), cell(token)],
        D::InvalidIssuerToken,
    );
}
pub(crate) fn capacity_user(p: &mut Plan, token: &str, bytes: i64, objects: i64) {
    p.require(
        "SELECT 1 WHERE NOT EXISTS(
        SELECT 1 FROM credentials c JOIN grant_ancestors a ON a.descendant=c.grant_id
        JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id
        WHERE c.kind='user' AND c.hash=?1
        AND (u.bytes+?2>g.max_bytes OR u.objects+?3>g.max_objects))",
        vec![cell(token), Cell::Integer(bytes), Cell::Integer(objects)],
        D::QuotaExceeded,
    );
}
fn scope(p: &mut Plan, scope: &str) {
    let (low, high) = range(scope);
    p.add(
        "INSERT INTO scope_usage(scope,bytes,objects)
        SELECT ?1,coalesce(sum(bytes+512),0),count(*) FROM objects
        WHERE key>=?2 AND key<?3 AND NOT EXISTS(SELECT 1 FROM scope_usage WHERE scope=?1)
        ON CONFLICT(scope) DO NOTHING",
        vec![cell(scope), cell(low), cell(high)],
    );
}

impl<E: Executor> Metadata<E> {
    pub fn startup(&self, random: &mut impl Random) -> Result<Option<IssuedGrant>> {
        let mut p = Plan::new(Mode::Read);
        p.add("SELECT id FROM grants WHERE parent IS NULL", vec![]);
        if !p.run(&self.executor)?[0].rows.is_empty() {
            return Ok(None);
        }
        let (id, token) = identity(random)?;
        let mut p = Plan::new(Mode::Write);
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM grants)",
            vec![],
            Error::Database,
        );
        scope(&mut p, "*");
        p.change(
            "INSERT INTO grants VALUES(?1,NULL,'*',127,NULL,NULL)",
            vec![cell(&id)],
            D::RandomFailed,
        );
        p.change(
            "INSERT INTO credentials VALUES(?1,?1,'issuer',?2,?3)",
            vec![cell(&id), cell(digest(token.as_bytes())), cell(&token)],
            D::RandomFailed,
        );
        p.run(&self.executor)?;
        Ok(Some(IssuedGrant {
            id,
            issuer_token: token,
            locations: "*".into(),
            operations: Operation::ALL.to_vec(),
            max_bytes: None,
            max_objects: None,
        }))
    }

    pub fn local_root(&self) -> Result<Option<(String, String)>> {
        let mut p = Plan::new(Mode::Read);
        p.add("SELECT g.id,c.root_token FROM grants g JOIN credentials c ON c.id=g.id WHERE g.parent IS NULL AND c.kind='issuer'",vec![]);
        let r = p.run(&self.executor)?;
        match r[0].rows.as_slice() {
            [] => Ok(None),
            [r] => Ok(Some((text(&r[0])?, text(&r[1])?))),
            _ => Err(Error::Database),
        }
    }

    pub fn delegate(
        &self,
        token: &str,
        spec: GrantSpec,
        random: &mut impl Random,
    ) -> Result<IssuedGrant> {
        // Keep the specification's error priority: authenticate and check
        // delegate before validating subordinate scope/operations/limits.
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Write);
        require_user(&mut p, &token, Operation::Delegate);
        if !valid_scope(&spec.locations) {
            p.require("SELECT 1 WHERE 0", vec![], D::InvalidLocations);
            p.run(&self.executor)?;
            return Err(Error::Database);
        }
        p.require(
            &format!("SELECT 1 {USER} AND {SCOPE_SUBSET}"),
            vec![cell(&token), cell(&spec.locations)],
            D::OutsideScope,
        );
        let bits = match mask(&spec.operations) {
            Ok(bits) => bits,
            Err(e) => {
                p.require("SELECT 1 WHERE 0", vec![], e);
                p.run(&self.executor)?;
                return Err(Error::Database);
            }
        };
        p.require(
            &format!("SELECT 1 {USER} AND g.operations&?2=?2"),
            vec![cell(&token), Cell::Integer(bits)],
            D::ForbiddenOperation,
        );
        if !finite(spec.max_bytes) || !finite(spec.max_objects) {
            p.require("SELECT 1 WHERE 0", vec![], D::InvalidLimits);
            p.run(&self.executor)?;
            return Err(Error::Database);
        }
        capacity_user(&mut p, &token, 2048, 0);
        let (id, issuer) = identity(random)?;
        scope(&mut p, &spec.locations);
        p.change(
            &format!("INSERT INTO grants SELECT ?2,g.id,?3,?4,?5,?6 {USER}"),
            vec![
                cell(&token),
                cell(&id),
                cell(&spec.locations),
                Cell::Integer(bits),
                Cell::Integer(spec.max_bytes as i64),
                Cell::Integer(spec.max_objects as i64),
            ],
            D::RandomFailed,
        );
        p.change(
            "INSERT INTO credentials VALUES(?1,?1,'issuer',?2,NULL)",
            vec![cell(&id), cell(digest(issuer.as_bytes()))],
            D::RandomFailed,
        );
        p.run(&self.executor)?;
        Ok(IssuedGrant {
            id,
            issuer_token: issuer,
            locations: spec.locations,
            operations: spec.operations,
            max_bytes: Some(spec.max_bytes),
            max_objects: Some(spec.max_objects),
        })
    }

    pub fn issue(
        &self,
        id: &str,
        issuer: &str,
        random: &mut impl Random,
    ) -> Result<IssuedCredential> {
        let mut p = Plan::new(Mode::Write);
        require_issuer(&mut p, id, &digest(issuer.as_bytes()));
        p.require("SELECT 1 WHERE NOT EXISTS(
            SELECT 1 FROM grant_ancestors a JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id
            WHERE a.descendant=?1 AND EXISTS(SELECT 1 FROM credentials WHERE grant_id=?1 AND kind='user')
            AND (u.bytes+128>g.max_bytes OR u.objects>g.max_objects))",vec![cell(id)],D::QuotaExceeded);
        let (user_id, user_token) = identity(random)?;
        p.change(
            "INSERT INTO credentials VALUES(?1,?2,'user',?3,NULL)",
            vec![
                cell(&user_id),
                cell(id),
                cell(digest(user_token.as_bytes())),
            ],
            D::RandomFailed,
        );
        p.run(&self.executor)?;
        Ok(IssuedCredential {
            grant_id: id.into(),
            user_id,
            user_token,
        })
    }

    pub fn revoke_user(&self, id: &str, issuer: &str, user_id: &str) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        require_issuer(&mut p, id, &digest(issuer.as_bytes()));
        p.change(
            "DELETE FROM credentials WHERE grant_id=?1 AND kind='user' AND id=?2",
            vec![cell(id), cell(user_id)],
            D::CredentialMissing,
        );
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn revoke_grant(&self, id: &str, issuer: &str) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        require_issuer(&mut p, id, &digest(issuer.as_bytes()));
        p.change(
            "DELETE FROM grants WHERE id=?1",
            vec![cell(id)],
            D::GrantMissing,
        );
        p.add("DELETE FROM scope_usage WHERE NOT EXISTS(SELECT 1 FROM grants WHERE grants.scope=scope_usage.scope)",vec![]);
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn inspect(&self, id: &str, token: &str) -> Result<GrantView> {
        let mut p = Plan::new(Mode::Read);
        p.require(
            &format!("SELECT 1 {USER} AND g.id=?2"),
            vec![cell(digest(token.as_bytes())), cell(id)],
            D::InvalidUserToken,
        );
        let i = p.add(
            "SELECT g.id,g.parent,g.scope,g.operations,g.max_bytes,g.max_objects,
            (SELECT count(*) FROM credentials WHERE grant_id=g.id AND kind='user'),u.bytes,u.objects
            FROM grants g JOIN grant_usage u ON u.id=g.id WHERE g.id=?1",
            vec![cell(id)],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[i].rows.as_slice() else {
            return Err(Error::Database);
        };
        Ok(GrantView {
            id: text(&row[0])?,
            parent: optional_text(&row[1])?,
            locations: text(&row[2])?,
            operations: operations(number(&row[3])? as i64)?,
            max_bytes: optional_number(&row[4])?,
            max_objects: optional_number(&row[5])?,
            user_count: usize::try_from(number(&row[6])?).map_err(|_| Error::Database)?,
            usage: Usage {
                bytes: number(&row[7])?,
                objects: number(&row[8])?,
            },
        })
    }

    pub fn list(
        &self,
        token: &str,
        scope: &str,
        limit: usize,
        after: Option<&str>,
    ) -> Result<Page> {
        if !valid_scope(scope) {
            return Err(D::InvalidLocations.into());
        }
        if !(1..=1000).contains(&limit) || after.is_some_and(|a| !valid_key(a)) {
            return Err(D::InvalidPage.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Read);
        p.output_capacity((limit + 1) * 512 + 4096);
        require_user(&mut p, &token, Operation::List);
        p.require(
            &format!("SELECT 1 {USER} AND {SCOPE_SUBSET}"),
            vec![cell(&token), cell(scope)],
            D::OutsideScope,
        );
        let (low, high) = range(scope);
        let i = p.add(
            "SELECT key FROM objects WHERE key>=?1 AND key<?2 AND key>?3 ORDER BY key LIMIT ?4",
            vec![
                cell(low),
                cell(high),
                cell(after.unwrap_or("")),
                Cell::Integer((limit + 1) as i64),
            ],
        );
        let r = p.run(&self.executor)?;
        let mut keys = r[i]
            .rows
            .iter()
            .map(|r| text(&r[0]))
            .collect::<Result<Vec<_>>>()?;
        let next = if keys.len() > limit {
            keys.pop();
            keys.last().cloned()
        } else {
            None
        };
        Ok(Page { keys, next })
    }
}
