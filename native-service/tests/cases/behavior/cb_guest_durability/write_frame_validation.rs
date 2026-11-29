//! Bounded fake-transport malformed write replies.
use super::cap::{call, disk_atom, wire};
use super::support::{ops, path};

#[test]
fn write_count_beyond_chunk_is_rejected_without_publish() {
    call::configure(None);
    // 7-byte payload, but the reply claims 9 bytes were written. Advancing by
    // 9 ends the loop early and would silently commit a truncated temp file.
    call::set_scripted(vec![Ok((9, Vec::new()))]);
    assert_eq!(disk_atom::write_atomic(&path("user"), b"payload"), Err(-1));
    let log = call::take_log();
    assert!(
        !ops(&log).contains(&wire::RENAME),
        "no rename may publish an incomplete durable write"
    );
    assert!(
        ops(&log).contains(&wire::DELETE),
        "the incomplete temp file must be cleaned up"
    );
}

#[test]
fn write_count_beyond_remaining_chunk_is_rejected() {
    call::configure(None);
    // 8192 + 808 bytes: the second reply claims 900, beyond the 808 remaining.
    let mut bytes = vec![0x5a; 8192 + 808];
    call::set_scripted(vec![Ok((8192, Vec::new())), Ok((900, Vec::new()))]);
    assert_eq!(disk_atom::write_atomic(&path("user"), &bytes), Err(-1));
    bytes.clear();
    assert!(!ops(&call::take_log()).contains(&wire::RENAME));
}
