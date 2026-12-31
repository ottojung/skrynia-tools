use super::*;

mod judged;
mod lagging;
mod mistake;
mod permission;
mod random;
mod restarted;
mod restored;

/// Two replicas, repeated failovers, and former leaders with lost changes.
#[test]
fn leadership_moves_and_lost_changes_are_undone() {
    let a = Host::leader("a");
    let hosts = [Host::replica("b", &a), Host::replica("c", &a), a];
    let mut e = Entropy(2);
    let mut lead = 2;
    mutate(&hosts[2], &mut e, 30);
    let mut undone = 0;
    for round in 0..9 {
        let names: Vec<_> = hosts.iter().map(|h| h.name.as_str()).collect();
        for i in 0..3 {
            if i != lead {
                let full = copy(&hosts[lead], &hosts[i]).0.is_some_and(|h| h.full);
                assert!(!full || round == 0, "round {round}: needless full pass");
                same(&hosts[lead], &hosts[i]);
            }
        }
        hosts[lead].prune(&names);
        mutate(&hosts[lead], &mut e, 6);
        // One replica gets these changes, the other does not.
        let next = (lead + 1) % 3;
        copy(&hosts[lead], &hosts[next]);
        mutate(&hosts[lead], &mut e, 5);
        undone += hosts[lead].state().sequence - hosts[next].state().sequence;
        assert!(hosts[next].promote(Role::Replica) > hosts[lead].state().term);
        hosts[lead].step_down();
        lead = next;
        mutate(&hosts[lead], &mut e, 5);
    }
    assert!(undone > 25);
}
