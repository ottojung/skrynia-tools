use super::{Host, Known, Role, store};

pub(super) fn ago(at: Option<i64>) -> String {
    at.map_or("never".into(), |t| {
        format!("{} s ago", (store::now() - t).max(0) / 1000)
    })
}

pub(super) fn show(h: &Host, known: &[Known]) {
    println!(
        "role {}, term {}, position {}",
        h.role.text(),
        store::round(h.term),
        h.sequence
    );
    if let Some(to) = &h.handover {
        println!("handing over to {to}");
    }
    println!("change log {} of {} rows", h.changed, h.rows);
    for k in known {
        let full = h.role == Role::Leader && k.retained.is_none();
        println!(
            "{}: {}, term {}, position {}, seen {}{}",
            k.name,
            k.role.as_deref().unwrap_or("unknown"),
            store::round(k.term.unwrap_or(0)),
            k.sequence.unwrap_or(0),
            ago(k.seen_at),
            if full { ", needs a full pass" } else { "" }
        );
    }
}
