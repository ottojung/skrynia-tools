use super::{Host, Known, Role, store};

pub(super) fn ago(at: Option<i64>) -> String {
    let age = at.map(|t| store::now() - t);
    match age {
        None => "never".into(),
        Some(age) if age < 0 => "at an unknown time (the clock was changed)".into(),
        Some(age) => format!("{} s ago", age / 1000),
    }
}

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
    if let Some(to) = &h.handover {
        println!("handing over to {to}");
    }
    if h.role == Role::Replica {
        println!("last known to hold everything: {}", ago(h.complete_at));
    }
    println!("change log {} of {} rows", h.changed, h.rows);
    for k in known {
        let full = h.role == Role::Leader && k.retained.is_none();
        println!(
            "{}: {}, term {}, position {}, seen {}{}",
            k.name,
            k.role.as_deref().unwrap_or("unknown"),
            k.term.unwrap_or(0),
            k.sequence.unwrap_or(0),
            ago(k.seen_at),
            if full { ", needs a full pass" } else { "" }
        );
    }
}
