use super::*;

#[test]
fn default_and_explicit_events_describe_the_same_subscription() {
    let mut f = F::new();
    let c = PushConfig::default();
    let endpoint = "https://push.example.com/a";
    let a = f.add("x/*", endpoint, None, &c).unwrap();
    let mut again = f.request("x/*", endpoint);
    again.capability = Some(&a.capability);
    again.events = Some(vec!["replace".into(), "delete".into(), "create".into()]);
    let deduped = f.send(again, &c).unwrap();
    assert_eq!(deduped.id, a.id);
    assert!(deduped.deduped);
}
