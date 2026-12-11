use p256::SecretKey;
use p256::elliptic_curve::sec1::ToEncodedPoint;
use webpush_sender::vapid::VapidKey;

pub const PRIV: [u8; 32] = [3u8; 32];

pub fn vapid_key() -> VapidKey {
    VapidKey::from_slice(&PRIV).expect("valid disposable key")
}
