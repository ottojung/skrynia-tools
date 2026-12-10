mod common;

use common::{
    FakeP1, FixedRng, ManualClock, ScriptedTransport, build, config, frame, resolver, sub_json,
    vapid_key,
};
use webpush_sender::{Error, Pump};

#[test]
fn private_dns_answer_is_retried_without_sending_or_ack() {
    let cfg = config();
    let p1 = FakeP1::new(vec![1], frame(&[sub_json("https://push.example/p")]));
    let r = resolver(&[("push.example", "10.1.2.3")]);
    let out = ScriptedTransport::new(vec![201]);
    let rng = FixedRng { seed: [4u8; 32] };
    let clock = ManualClock::new(0);
    let key = vapid_key();
    let mut pump = build(&cfg, &p1, &out, &r, &key, &rng, &clock);
    // No global DNS address is transient, never a successful delivery.
    assert_eq!(
        pump.run_once().unwrap_err(),
        Error::Transport("no-public-address")
    );
    assert!(out.calls.borrow().is_empty());
    assert!(!p1.opcodes().contains(&22));
}

#[test]
fn invalid_config_and_frame_fail_closed() {
    let mut cfg = config();
    let p1 = FakeP1::new(vec![], vec![]);
    let r = resolver(&[("push.example", "93.184.216.34")]);
    let out = ScriptedTransport::new(vec![]);
    let rng = FixedRng { seed: [4u8; 32] };
    let clock = ManualClock::new(0);
    let key = vapid_key();
    assert!(Pump::new(&cfg, &p1, &out, &r, &key, &rng, &clock).is_ok());
    cfg.key.clear();
    assert!(matches!(
        Pump::new(&cfg, &p1, &out, &r, &key, &rng, &clock),
        Err(Error::Config("key"))
    ));
    for k in [b"*".as_slice(), b"a/*", b"/a", b"a//b", b"a\x7f"] {
        cfg.key = k.to_vec();
        assert!(Pump::new(&cfg, &p1, &out, &r, &key, &rng, &clock).is_err());
    }
    common::exact_key_grammar_copies_agree();
    assert!(webpush_sender::sub::parse_frame(&[1, 0, 0, 0]).is_err());
}

#[test]
fn runtime_config_lock_and_dir_are_safe() {
    common::proc::hermetic();
}
