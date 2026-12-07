use super::{CAP_LEN, Error, MAX_KEY, Result};

/// The sender only presents its scoped bearer; P1 verifies the durable grant.
///
/// Exact object keys only, mirroring P1 `native-service/.../appdata/path.rs::
/// valid_key`: reject empty, overlong, prefix (`/`-empty segments), wildcard
/// (`*` is not in the allowed alphabet), foreign bytes (controls, DEL 0x7f,
/// or anything outside `[A-Za-z0-9_.-]` with `.` never leading a segment).
/// Fail closed here so a wildcard/prefix config can never reach P1.
pub fn valid_exact_key(key: &[u8]) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY
        && key.split(|&b| b == b'/').all(|part| {
            !part.is_empty()
                && part.iter().enumerate().all(|(i, c)| {
                    c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-' || (i > 0 && *c == b'.')
                })
        })
}

pub fn check_scope(cap: &[u8], ns: &[u8], key: &[u8]) -> Result<()> {
    if cap.len() != CAP_LEN || ns.len() != CAP_LEN {
        return Err(Error::P1(9));
    }
    if key.is_empty() || key.len() > MAX_KEY {
        return Err(Error::Config("scope-key"));
    }
    if !valid_exact_key(key) {
        return Err(Error::Config("scope-bytes"));
    }
    Ok(())
}

#[cfg(test)]
mod exact {
    use super::{check_scope, valid_exact_key};
    #[test]
    fn exact_accept_reject() {
        for k in [
            b"a".as_slice(),
            b"notice/arrival",
            b"traveller-tes-v1/sub",
            b"a.b/c-d_e",
        ] {
            assert!(valid_exact_key(k));
            assert!(check_scope(&[7u8; 32], &[9u8; 32], k).is_ok());
        }
        for k in [
            b"*".as_slice(),
            b"a/*",
            b"/a",
            b"a/",
            b"a//b",
            b".a",
            b"a/.b",
            b"a\x7f",
            b"",
        ] {
            assert!(!valid_exact_key(k));
            assert!(check_scope(&[7u8; 32], &[9u8; 32], k).is_err());
        }
    }
}
