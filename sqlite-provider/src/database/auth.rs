use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
pub(super) fn authorize(ctx: AuthContext<'_>, write: bool) -> Authorization {
    use AuthAction::*;
    use Authorization::*;
    if ctx.database_name.is_some_and(|n| n != "main") {
        return Deny;
    }
    match ctx.action {
        Read { .. } | Select | Recursive => Allow,
        Function { function_name } if !function_name.eq_ignore_ascii_case("load_extension") => {
            Allow
        }
        Insert { .. }
        | Update { .. }
        | Delete { .. }
        | CreateTable { .. }
        | CreateIndex { .. }
        | CreateTrigger { .. }
        | CreateView { .. }
        | DropTable { .. }
        | DropIndex { .. }
        | DropTrigger { .. }
        | DropView { .. }
        | AlterTable { .. }
        | Reindex { .. }
        | Analyze { .. }
            if write =>
        {
            Allow
        }
        _ => Deny,
    }
}
