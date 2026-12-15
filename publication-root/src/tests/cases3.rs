use super::{Fake, bridge, frame};
const PUBLIC: &[u8] = b"apps/hello/releases/r1/index.html";
fn request(publish: bool) -> frame::Request {
    frame::Request {
        publish,
        path: PUBLIC.to_vec(),
    }
}
#[test]
fn publish_and_unpublish_pass_exact_path_and_status() {
    let mut fake = Fake::default();
    assert_eq!(bridge::run(&mut fake, &request(true)), bridge::OK);
    fake.provider = 4;
    assert_eq!(bridge::run(&mut fake, &request(false)), 4);
    assert_eq!(
        fake.invokes,
        vec![(true, PUBLIC.to_vec()), (false, PUBLIC.to_vec())]
    );
}
#[test]
fn uncertain_outcome_is_not_replayed() {
    let mut fake = Fake {
        trap: true,
        ..Fake::default()
    };
    assert_eq!(bridge::run(&mut fake, &request(true)), bridge::UNKNOWN);
    assert_eq!(fake.invokes, vec![(true, PUBLIC.to_vec())]);
}
