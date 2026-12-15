use crate::{Keys, Vapid, vapid_key};
use base64ct::{Base64UrlUnpadded, Encoding};
use p256::{SecretKey, elliptic_curve::sec1::ToEncodedPoint};

fn public(secret: &[u8; 32]) -> String {
    Base64UrlUnpadded::encode_string(
        SecretKey::from_slice(secret)
            .unwrap()
            .public_key()
            .to_encoded_point(false)
            .as_bytes(),
    )
}

pub fn keys() -> Keys {
    Keys {
        p256dh: public(&[7; 32]),
        auth: Base64UrlUnpadded::encode_string(&[9; 16]),
    }
}

pub fn vapid() -> Vapid {
    Vapid {
        private_key: Base64UrlUnpadded::encode_string(&[5; 32]),
        public_key: public(&[5; 32]),
    }
}

#[test]
fn vapid_pair_is_checked() {
    assert_eq!(vapid_key(&vapid()).unwrap().public_bytes().len(), 65);
    let mut bad = vapid();
    bad.public_key = public(&[7; 32]);
    assert!(vapid_key(&bad).is_err());
    bad.private_key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into();
    assert!(vapid_key(&bad).is_err());
}
