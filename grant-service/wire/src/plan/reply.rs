use super::{Change, Error, Plan, Result, State, fail};
use crate::success_frame;
use serde_json::Value;

pub(super) fn reply(value: Value, body: &[u8], mutation: Option<(State, Change)>) -> Plan {
    match success_frame(value, body) {
        Ok(reply) => Plan { reply, mutation },
        Err(_) => fail("internal"),
    }
}

pub(super) fn val(v: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(v).map_err(|_| Error::InvalidState)
}
