//! Public program IDs are routing names, never authentication credentials.
use anyhow::{Result, bail};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgramId([u8; 32]);

impl ProgramId {
    pub fn from_hex(text: &str) -> Result<Self> {
        let mut raw = [0u8; 32];
        hex::decode_to_slice(text, &mut raw)
            .map_err(|_| anyhow::anyhow!("invalid 32-byte program ID"))?;
        Ok(Self(raw))
    }

    pub fn frame(&self, payload: &[u8]) -> Result<Vec<u8>> {
        let len = payload
            .len()
            .checked_add(self.0.len())
            .ok_or_else(|| anyhow::anyhow!("invocation length overflow"))?;
        let mut out = Vec::new();
        if out.try_reserve_exact(len).is_err() {
            bail!("cannot allocate invocation frame");
        }
        out.extend_from_slice(&self.0);
        out.extend_from_slice(payload);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::ProgramId;

    #[test]
    fn opaque_id_prefix_preserves_payload() {
        let id = ProgramId::from_hex(&"ab".repeat(32)).unwrap();
        assert_eq!(id.frame(b"").unwrap(), vec![0xab; 32]);
        assert_eq!(
            id.frame(b"\x00\xff").unwrap(),
            [vec![0xab; 32], vec![0, 255]].concat()
        );
        for invalid in ["", "ab", &"ab".repeat(33), &"zz".repeat(32)] {
            assert!(ProgramId::from_hex(invalid).is_err());
        }
    }
}
