use serde::Deserialize;
use skrynia_grant_model::Operation;

#[derive(Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Request {
    Get {
        key: String,
    },
    Head {
        key: String,
    },
    Create {
        token: String,
        key: String,
    },
    Modify {
        token: String,
        key: String,
        if_sha256: Option<String>,
    },
    Delete {
        token: String,
        key: String,
        if_sha256: Option<String>,
    },
    Publish {
        token: String,
        key: String,
        if_sha256: String,
    },
    Unpublish {
        token: String,
        key: String,
    },
    List {
        token: String,
        locations: String,
        limit: Option<usize>,
        after: Option<String>,
    },
    Delegate {
        token: String,
        locations: String,
        operations: Vec<Operation>,
        max_bytes: u64,
        max_objects: u64,
    },
    Inspect {
        token: String,
        id: String,
    },
    IssueToken {
        token: String,
        id: String,
    },
    RevokeToken {
        token: String,
        id: String,
        user_id: String,
    },
    RevokeGrant {
        token: String,
        id: String,
    },
    Vapid,
    Subscribe {
        token: Option<String>,
        capability: Option<String>,
        locations: String,
        events: Option<Vec<String>>,
        endpoint: String,
        keys: SubscriptionKeys,
    },
    UpdateSubscription {
        id: String,
        capability: String,
        endpoint: Option<String>,
        keys: Option<SubscriptionKeys>,
    },
    Unsubscribe {
        id: String,
        capability: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionKeys {
    pub p256dh: String,
    pub auth: String,
}

impl Request {
    pub fn has_object_body(&self) -> bool {
        matches!(self, Self::Create { .. } | Self::Modify { .. })
    }
    pub fn is_push(&self) -> bool {
        matches!(
            self,
            Self::Vapid
                | Self::Subscribe { .. }
                | Self::UpdateSubscription { .. }
                | Self::Unsubscribe { .. }
        )
    }
}
