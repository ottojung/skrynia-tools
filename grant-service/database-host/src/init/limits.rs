use super::{DEFAULT_STAGE_BYTES, DEFAULT_STAGE_UPLOADS};

type Error = Box<dyn std::error::Error>;

fn limit(name: &str, default: u64) -> Result<u64, Error> {
    match std::env::var_os(name) {
        None => Ok(default),
        Some(v) => Ok(v.to_str().ok_or("non-UTF8 staging limit")?.parse()?),
    }
}

pub(super) fn staging() -> Result<(u64, u64), Error> {
    let bytes = limit("SKRYNIA_MAX_STAGING_BYTES", DEFAULT_STAGE_BYTES)?;
    let uploads = limit("SKRYNIA_MAX_STAGING_UPLOADS", DEFAULT_STAGE_UPLOADS)?;
    if !(1..=9_007_199_254_740_991).contains(&bytes) || !(1..=1_000_000).contains(&uploads) {
        return Err("invalid staging limits".into());
    }
    Ok((bytes, uploads))
}
