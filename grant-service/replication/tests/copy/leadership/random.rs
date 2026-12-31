use super::*;

/// Hosts copy at random times, so some are several terms behind.
#[test]
fn hosts_that_lag_behind_still_converge() {
    for seed in 0..12 {
        let a = Host::leader("a");
        let mut e = Entropy(seed * 7919 + 11);
        let hosts = [
            Host::replica("b", &a),
            Host::replica("c", &a),
            Host::replica("d", &a),
            a,
        ];
        let mut lead = 3;
        hosts[..3].iter().for_each(|h| drop(copy(&hosts[3], h)));
        for _ in 0..25 {
            let next = (lead + 1 + e.draw() as usize % 3) % 4;
            match e.draw() % 10 {
                0..5 => mutate(&hosts[lead], &mut e, 3),
                5..8 => {
                    copy(&hosts[lead], &hosts[next]);
                    same(&hosts[lead], &hosts[next]);
                }
                _ => {
                    let term = hosts.iter().map(|h| h.state().term).max().unwrap();
                    let conn = hosts[next].conn();
                    store::saw(&conn, &hosts[lead].name, Role::Leader, term, 0).unwrap();
                    hosts[next].promote(Role::Replica);
                    hosts[lead].step_down();
                    lead = next;
                }
            }
        }
    }
}
