use serde::Deserialize;

mod grant;
mod object;
mod push;

pub use grant::{Delegation, GrantAccess, TokenRevocation};
pub use object::{Listing, Object, ObjectChange, ObjectWrite, Publication};
pub use push::{NewSubscription, SubscriptionAccess, SubscriptionKeys, SubscriptionUpdate};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    Get(Object),
    Head(Object),
    Create(ObjectWrite),
    Modify(ObjectChange),
    Delete(ObjectChange),
    Publish(Publication),
    Unpublish(ObjectWrite),
    List(Listing),
    Delegate(Delegation),
    Inspect(GrantAccess),
    IssueToken(GrantAccess),
    RevokeToken(TokenRevocation),
    RevokeGrant(GrantAccess),
    Vapid,
    Subscribe(NewSubscription),
    UpdateSubscription(SubscriptionUpdate),
    Unsubscribe(SubscriptionAccess),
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
