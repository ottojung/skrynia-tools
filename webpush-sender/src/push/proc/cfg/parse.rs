use super::RuntimeConfig;
use super::field::{str_field, u16_field, u64_field, usize_field};
use super::hex::hex32;
use super::pump::parse_pump;
use super::{Error, ProgramEndpoint, Result};
use serde_json::Value;
use std::net::IpAddr;
use std::path::PathBuf;

pub(super) fn parse(v: &Value) -> Result<RuntimeConfig> {
    let edge = parse_endpoint(v.get("endpoint").ok_or(Error::Config("config-endpoint"))?)?;
    let pump = parse_pump(v)?;
    let vapid_private_key = hex32(v, "vapid_private_key")?;
    let ledger_dir = PathBuf::from(str_field(v, "ledger_dir")?);
    let poll_ms = u64_field(v, "poll_ms")?;
    if !(250..=300_000).contains(&poll_ms) {
        return Err(Error::Config("config-poll"));
    }
    Ok(RuntimeConfig {
        edge,
        pump,
        vapid_private_key,
        ledger_dir,
        poll_ms,
    })
}

fn parse_endpoint(v: &Value) -> Result<ProgramEndpoint> {
    let ip: IpAddr = str_field(v, "ip")?
        .parse()
        .map_err(|_| Error::Config("config-endpoint"))?;
    let edge = ProgramEndpoint {
        ip,
        port: u16_field(v, "port")?,
        program_id: hex32(v, "program_id")?,
        timeout_ms: u64_field(v, "timeout_ms")?,
        max_request_bytes: usize_field(v, "max_request_bytes")?,
        max_response_bytes: usize_field(v, "max_response_bytes")?,
    };
    edge.validate()?;
    Ok(edge)
}
