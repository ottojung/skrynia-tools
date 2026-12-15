/// Delivery parameters independent of how subscriptions are persisted.
#[derive(Clone, Copy)]
pub struct DeliveryPolicy<'a> {
    pub vapid_subject: &'a str,
    pub ttl_secs: u32,
    pub topic: &'a [u8; 16],
}
