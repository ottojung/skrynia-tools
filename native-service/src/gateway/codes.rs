//! Target error classification shared by the compiled guest and host tests.
//!
//! Only the kernel's explicit ENOENT means absence. EBADF, EIO, ENOTSUP and
//! unsafe-path failures stay hard errors, so a broken descriptor or a failed
//! operation is never silently reinterpreted as a missing object.
pub const E_NOENT: i32 = -8;

pub fn is_missing(code: i32) -> bool {
    code == E_NOENT
}

/// Convert a transport failure to the guest's signed 32-bit error code.
pub fn guest_error(code: i64) -> i32 {
    match i32::try_from(code) {
        Ok(error) if error < 0 => error,
        _ => super::ops::ERR_INVAL as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::{guest_error, is_missing};

    #[test]
    fn wide_transport_errors_cannot_alias_success_or_absence() {
        for code in [-4294967296i64, -4294967304, i64::MIN, i64::MAX, 0, 1] {
            assert_eq!(guest_error(code), -3);
        }
        for code in [i32::MIN, -77, -8, -3, -1] {
            assert_eq!(guest_error(i64::from(code)), code);
        }
    }

    #[test]
    fn only_explicit_enoent_means_absence() {
        assert!(is_missing(-8));
        for failure in [0, -1, -2, -3, -4, -5, -6, -7, 1, 255] {
            assert!(!is_missing(failure), "{failure} must not mean missing");
        }
    }
}
