mod vapid;
pub use vapid::Vapid;

use crate::Keys;
use base64ct::{Base64UrlUnpadded, Encoding};
use p256::PublicKey;

pub fn valid_keys(keys: &Keys) -> bool {
    let Ok(auth) = Base64UrlUnpadded::decode_vec(&keys.auth) else {
        return false;
    };
    let Ok(public) = Base64UrlUnpadded::decode_vec(&keys.p256dh) else {
        return false;
    };
    auth.len() == 16
        && public.len() == 65
        && public[0] == 4
        && PublicKey::from_sec1_bytes(&public).is_ok()
}
