use crate::snapshot::Vapid;
use base64ct::{Base64UrlUnpadded, Encoding};
use p256::{SecretKey, elliptic_curve::sec1::ToEncodedPoint};
use webpush_sender::{Error, Result, vapid::VapidKey};

/// Validate the VAPID keypair stored in the same grant-service snapshot and
/// return the signing key. There is no second VAPID file.
pub fn key(vapid: &Vapid) -> Result<VapidKey> {
    let private = Base64UrlUnpadded::decode_vec(&vapid.private_key)
        .map_err(|_| Error::Crypto("vapid-private"))?;
    let public = Base64UrlUnpadded::decode_vec(&vapid.public_key)
        .map_err(|_| Error::Crypto("vapid-public"))?;
    if private.len() != 32 || public.len() != 65 || public[0] != 4 {
        return Err(Error::Crypto("vapid-size"));
    }
    let secret = SecretKey::from_slice(&private).map_err(|_| Error::Crypto("vapid-private"))?;
    if secret.public_key().to_encoded_point(false).as_bytes() != public.as_slice() {
        return Err(Error::Crypto("vapid-pair"));
    }
    VapidKey::from_slice(&private)
}
