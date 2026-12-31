use super::*;
use skrynia_grant_push::{Keys, Registration};

pub fn request<'a>(f: &Fixture, token: Option<&'a str>) -> Registration<'a> {
    Registration {
        token,
        capability: None,
        locations: "board/*",
        events: None,
        endpoint: "https://example.com/push",
        keys: Keys {
            p256dh: f.metadata.vapid().unwrap(),
            auth: "AAAAAAAAAAAAAAAAAAAAAA".into(),
        },
    }
}
