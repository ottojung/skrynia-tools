use crate::{Keys, PushError};
use base64ct::{Base64UrlUnpadded, Encoding};
use p256::{PublicKey, SecretKey, elliptic_curve::sec1::ToEncodedPoint};
use serde::{Deserialize, Serialize};
use skrynia_grant_model::Random;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Vapid {
    pub private_key: String,
    pub public_key: String,
}
impl Vapid {
    pub fn generate(random: &mut impl Random) -> Result<Self, PushError> {
        for _ in 0..128 {
            let mut bytes = [0; 32];
            random.fill(&mut bytes).map_err(|_| PushError::Internal)?;
            if let Ok(secret) = SecretKey::from_slice(&bytes) {
                return Ok(Self {
                    private_key: Base64UrlUnpadded::encode_string(&bytes),
                    public_key: Base64UrlUnpadded::encode_string(
                        secret.public_key().to_encoded_point(false).as_bytes(),
                    ),
                });
            }
        }
        Err(PushError::Internal)
    }
    pub fn validate(&self) -> bool {
        let Ok(bytes) = Base64UrlUnpadded::decode_vec(&self.private_key) else {
            return false;
        };
        let Ok(key) = SecretKey::from_slice(&bytes) else {
            return false;
        };
        bytes.len() == 32
            && self.public_key
                == Base64UrlUnpadded::encode_string(
                    key.public_key().to_encoded_point(false).as_bytes(),
                )
    }
}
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
