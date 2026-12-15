use crate::Batch;
use serde::{Deserialize, Serialize};

/// The trusted guest chooses an authorization read batch. Publish selects
/// exactly one text cell (the relative source path) from a batch result.
/// Unpublish needs no source. The operator supplies both confined roots.
#[derive(Debug, Serialize, Deserialize)]
pub enum PublicationAction {
    Publish { source_step: usize },
    Unpublish,
}

#[derive(Serialize)]
pub struct PublicationBatch<'a> {
    pub batch: &'a Batch,
    pub destination: &'a str,
    pub action: PublicationAction,
}

#[cfg(all(feature = "publication-ffi", not(target_arch = "wasm32")))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OwnedPublicationBatch {
    pub batch: Batch,
    pub destination: String,
    pub action: PublicationAction,
}
