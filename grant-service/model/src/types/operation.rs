use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Create,
    Modify,
    Delete,
    List,
    Delegate,
    Subscribe,
    Publish,
}

impl Operation {
    pub const ALL: [Self; 7] = [
        Self::Create,
        Self::Modify,
        Self::Delete,
        Self::List,
        Self::Delegate,
        Self::Subscribe,
        Self::Publish,
    ];
}
