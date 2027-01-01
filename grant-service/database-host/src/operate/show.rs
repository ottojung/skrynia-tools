use super::{Host, Known, Role, ago, began};

fn activity(h: &Host, running: bool) -> &'static str {
    match (running, h.role) {
        (false, _) => "the provider is not running",
        (_, Role::Replica) => "following",
        _ if h.serving => "serving",
        _ => "NOT serving; waiting for the other hosts or for the operator",
    }
}

pub(super) fn show(h: &Host, known: &[Known], running: bool) {
    println!(
        "role {}, term {}, position {}",
        h.role.text(),
        h.term,
        h.sequence
    );
    println!("{}", activity(h, running));
    println!("this term began {}", began(h.term));
    if let Some(to) = &h.handover {
        println!("handing over to {to}");
    }
    if h.role == Role::Replica {
        println!("last known to hold everything: {}", ago(h.complete_at));
    }
    println!("change log {} of {} rows", h.changed, h.rows);
    for k in known {
        let full = h.role == Role::Leader && k.retained.is_none();
        let lacks = h.sequence - k.sequence.unwrap_or(0);
        let lacks =
            (h.role == Role::Leader && k.term == Some(h.term) && lacks > 0).then_some(lacks);
        let behind = lacks.map_or(String::new(), |n| format!(", {n} changes behind"));
        println!(
            "{}: {}, term {} begun {}, position {}{}, answered {}, asked {}{}",
            k.name,
            k.role.as_deref().unwrap_or("unknown"),
            k.term.unwrap_or(0),
            began(k.term.unwrap_or(0)),
            k.sequence.unwrap_or(0),
            behind,
            ago(k.seen_at),
            ago(k.asked_at),
            if full { ", needs a full pass" } else { "" }
        );
    }
}
