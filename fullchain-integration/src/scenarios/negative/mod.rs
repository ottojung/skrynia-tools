//! Negative cases against the real chain.
mod p1_caps;
mod p1_caps_checks;
mod p1_caps_report;
mod p1_caps_support;
mod push;
mod push_one;
mod push_pump;
mod push_setup;
mod routing;
pub fn run(art: &std::path::Path, tmp: &std::path::Path) -> Vec<String> {
    let mut ev = p1_caps::run(art, &tmp.join("caps"));
    ev.extend(routing::run(art, &tmp.join("routing")));
    ev.extend(push::run(art, &tmp.join("push")));
    ev
}
