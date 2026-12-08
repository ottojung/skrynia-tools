//! Loopback-only public-ID HTTP adapter for ordinary P1 opcodes 20..=23.
mod call;
#[cfg(test)]
mod cases;
#[cfg(test)]
mod deadline;
mod endpoint;
#[cfg(test)]
mod guards;
#[cfg(test)]
mod mock;
#[cfg(test)]
mod mock_io;
#[cfg(test)]
mod mock_reply;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) use super::{Client, Config, P1Transport};
use super::{Error, P1Failure, Result};
pub use endpoint::ProgramEndpoint;

pub struct HttpP1 {
    edge: ProgramEndpoint,
    client: reqwest::blocking::Client,
}

impl HttpP1 {
    pub fn new(edge: ProgramEndpoint) -> Result<Self> {
        edge.validate()?;
        Ok(Self {
            client: call::client(&edge)?,
            edge,
        })
    }
}

impl super::P1Transport for HttpP1 {
    fn call(&self, req: &[u8]) -> core::result::Result<Vec<u8>, P1Failure> {
        call::post(&self.client, &self.edge, req)
    }
}

#[cfg(test)]
pub(super) use cases::{PROGRAM_ID, edge, res};
#[cfg(test)]
pub(super) use mock::{MockEdge, Reply};
#[cfg(test)]
pub(super) use mock_io::Seen;
