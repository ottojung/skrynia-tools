use super::{Caps, Pending, Record};
use base64ct::{Base64UrlUnpadded, Encoding};
use webpush_sender::{
    Error, Result,
    clock::Clock,
    push::{PushRequest, Rng, encrypt, topic_for},
    sub::{Resolver, Subscription, validate_url},
    vapid::{VapidKey, authorization},
};

fn decode(text: &str, expect: usize) -> Result<Vec<u8>> {
    let bytes = Base64UrlUnpadded::decode_vec(text).map_err(|_| Error::Crypto("key-b64"))?;
    if bytes.len() != expect {
        return Err(Error::Crypto("key-len"));
    }
    Ok(bytes)
}

pub fn build<R: Resolver, T, G: Rng, C: Clock>(
    record: &Record,
    pending: &Pending,
    key: &VapidKey,
    caps: &Caps<'_, R, T, G, C>,
) -> Result<PushRequest> {
    let target = validate_url(&record.endpoint, caps.resolver)?;
    let sub = Subscription {
        endpoint: record.endpoint.clone(),
        p256dh: decode(&record.keys.p256dh, 65)?,
        auth: decode(&record.keys.auth, 16)?,
    };
    let body = encrypt(b"changed", &sub, caps.rng)?;
    if body.is_empty() || body.len() > 4096 {
        return Err(Error::Quota);
    }
    let exp = caps.clock.now_ms() / 1000 + u64::from(caps.policy.ttl_secs);
    let aud = if target.port == 443 {
        format!("https://{}", target.host)
    } else {
        format!("https://{}:{}", target.host, target.port)
    };
    Ok(PushRequest {
        host: target.host.clone(),
        ip: target.ip,
        port: target.port,
        path: target.path.clone(),
        authorization: authorization(key, &key.sign(&aud, exp, caps.policy.vapid_subject)?),
        ttl: caps.policy.ttl_secs,
        topic: topic_for(caps.policy.topic, pending.generation, record.id.as_bytes()),
        body,
    })
}
