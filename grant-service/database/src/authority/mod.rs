use super::*;

mod capacity;
mod checks;
mod credentials;
mod delegate;
mod insert;
mod inspect;
mod list;
mod revoke;
mod root;

pub(crate) use capacity::capacity_user;
pub(crate) use checks::*;
use insert::*;

pub(crate) const USER: &str =
    "FROM credentials c JOIN grants g ON g.id=c.grant_id WHERE c.kind='user' AND c.hash=?1";
pub(crate) const SCOPE_KEY: &str = "(g.scope<>'' AND (g.scope=?2 OR (substr(g.scope,-1)='*' AND substr(?2,1,length(g.scope)-1)=substr(g.scope,1,length(g.scope)-1))))";
pub(crate) const SCOPE_SUBSET: &str = "(?2='' OR g.scope=?2 OR (substr(g.scope,-1)='*' AND substr(?2,1,length(g.scope)-1)=substr(g.scope,1,length(g.scope)-1)))";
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
