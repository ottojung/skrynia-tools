use skrynia_publish_provider::State;
use std::{path::PathBuf, sync::Arc};

/// Local storage the background work acts on.
#[derive(Clone)]
pub struct Local {
    pub path: PathBuf,
    pub versions: PathBuf,
    pub public: PathBuf,
    pub stage: PathBuf,
    pub links: Arc<State>,
}
