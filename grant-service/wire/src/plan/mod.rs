use crate::Request;
use skrynia_grant_model::{Error, ObjectMeta, Random, Result, State};

mod failure;
mod metadata;
mod mutation;
mod read;
mod reply;

pub use failure::error_frame_for;
use failure::fail;
pub use read::plan_body;
use reply::{reply, val};

/// Object bytes are either already in memory (tests, small callers) or a
/// private staged file that the durable adapter must publish atomically.
pub enum Body<'a> {
    Bytes(&'a [u8]),
    Staged { staged: String, meta: ObjectMeta },
}

/// An object mutation and the corresponding private metadata candidate.
/// The adapter must commit them as one recoverable transaction before
/// returning the acknowledgment. Grant revocation includes push cleanup.
pub enum Change {
    Metadata,
    Put { key: String, bytes: Vec<u8> },
    PutStaged { key: String, staged: String },
    Delete { key: String },
    Revoke { removed_subscriptions: Vec<String> },
}

pub struct Plan {
    pub reply: Vec<u8>,
    pub mutation: Option<(State, Change)>,
}

/// Read only authoritative bytes. The caller must hold its common
/// transaction/lease for the state read, planning and durable commit.
/// Push commands are returned to the shared push handler (None); this
/// planner does not claim to implement notification delivery.
pub fn plan(
    state: &State,
    req: Request,
    body: &[u8],
    random: &mut impl Random,
    read: impl FnOnce(&str) -> Result<Option<Vec<u8>>>,
) -> Option<Plan> {
    plan_body(state, req, Body::Bytes(body), random, read)
}
