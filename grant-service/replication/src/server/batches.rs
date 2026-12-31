use super::files::stream;
use super::waiting::waiting;
use super::*;
use std::{fs::File, io::Seek, time::Duration};

pub(super) async fn batches(
    State(shared): State<Arc<Shared>>,
    Json(req): Json<batch::Request>,
) -> std::result::Result<Response, Failure> {
    shared.known(&req.name)?;
    let mut work = Box::pin(blocking(move || build(&shared, &req)));
    let Ok(built) = tokio::time::timeout(Duration::from_secs(10), &mut work).await else {
        return Ok(waiting(work));
    };
    Ok(match built? {
        None => StatusCode::NO_CONTENT.into_response(),
        Some(file) => stream(file),
    })
}

fn build(shared: &Shared, req: &batch::Request) -> Result<Option<File>> {
    let mut conn = store::open(&shared.database)?;
    let h = store::host(&conn)?;
    if h.role != store::Role::Leader {
        return Err("this host does not lead".into());
    }
    // Before the snapshot, so nothing it names is deleted or forgotten.
    shared.holds.begin(&req.name, h.sequence);
    let full = req.full || req.base < h.pruned;
    store::retain(&conn, &req.name, if full { h.sequence } else { req.base })?;
    let dir = shared.database.parent().ok_or("invalid database path")?;
    let mut file = tempfile::tempfile_in(dir)?;
    let Some(header) = batch::build(&mut conn, req, &mut file)? else {
        shared.holds.release(&req.name, i64::MAX);
        return Ok(None);
    };
    if header.full {
        eprintln!("full pass for {} at {}", req.name, header.to);
    }
    shared.holds.renew(&req.name, file.metadata()?.len());
    file.rewind()?;
    Ok(Some(file))
}
