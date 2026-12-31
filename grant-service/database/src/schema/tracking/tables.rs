use super::{Table, table};

/// Uploads, retirement, version naming, public links and roles belong to one
/// host and are not listed.
pub const TABLES: &[Table] = &[
    table("scope_usage", 1, &["scope", "bytes", "objects"]),
    table(
        "grants",
        1,
        &[
            "id",
            "parent",
            "scope",
            "operations",
            "max_bytes",
            "max_objects",
        ],
    ),
    table(
        "credentials",
        1,
        &["id", "grant_id", "kind", "hash", "root_token"],
    ),
    table("grant_ancestors", 2, &["ancestor", "descendant"]),
    table("objects", 1, &["key", "bytes", "sha256", "version"]),
    table("publications", 1, &["key", "bytes", "sha256", "version"]),
    table("directories", 1, &["key"]),
    table(
        "subscriptions",
        1,
        &[
            "id", "grant_id", "scope", "events", "endpoint", "p256dh", "auth", "cap_hash",
        ],
    ),
    table(
        "outbox",
        1,
        &["subscription", "generation", "attempts", "next_at"],
    ),
    table(
        "push_config",
        1,
        &[
            "singleton",
            "generation",
            "max_subscriptions",
            "max_outbox",
            "vapid_private",
            "vapid_public",
        ],
    ),
];
