use super::*;
use skrynia_grant_replication::client::{Verdict, judge, leader};
use skrynia_grant_replication::config::peers;

mod outranked;
mod status;
use status::{status, verdict};

fn pair() -> [Host; 2] {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/1", b"one");
    copy(&a, &b);
    [a, b]
}

#[test]
fn a_replaced_leader_follows_and_the_new_one_is_not_disturbed() {
    let [a, b] = pair();
    assert_eq!(verdict(&a, &b), Verdict::Clear);
    b.promote(Role::Replica);
    assert_eq!(verdict(&a, &b), Verdict::Follow);
    assert_eq!(verdict(&b, &a), Verdict::Clear);
}

/// Neither host knows the other's term, so only a serving one may win.
#[test]
fn leaders_that_do_not_know_each_other_wait_for_the_operator() {
    let [a, b] = pair();
    a.promote(Role::Leader);
    b.promote(Role::Replica);
    let (new, old) = if a.state().term > b.state().term {
        (&a, &b)
    } else {
        (&b, &a)
    };
    store::start(&new.conn(), false).unwrap();
    store::start_serving(&old.conn()).unwrap();
    assert_eq!(verdict(new, old), Verdict::Rival);
    assert_eq!(verdict(old, new), Verdict::Rival);
    let seen = [old, new].map(|h| (peers("p=http://p").unwrap().remove(0), status(h)));
    assert_eq!(leader(&seen, 0).unwrap().1.name, old.name);
    store::start_serving(&new.conn()).unwrap();
    assert_eq!(verdict(old, new), Verdict::Follow);
}

#[test]
fn a_leader_that_lost_data_waits_for_the_operator() {
    let [a, b] = pair();
    let old = a.backup();
    a.write("x/2", b"two");
    copy(&a, &b);
    assert_eq!(verdict(&old, &b), Verdict::Rival);
    assert_eq!(verdict(&a, &b), Verdict::Clear);
}
