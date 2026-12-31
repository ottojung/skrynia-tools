use super::*;

pub struct Entropy(pub u64);
impl Entropy {
    pub fn draw(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

impl skrynia_grant_model::Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> skrynia_grant_model::Result<()> {
        for b in bytes {
            *b = self.draw() as u8;
        }
        Ok(())
    }
}

/// Random changes of every replicated kind.
pub fn mutate(h: &Host, e: &mut Entropy, n: usize) {
    for _ in 0..n {
        let key = format!("app/{}/{}", e.draw() % 3, e.draw() % 6);
        match e.draw() % 12 {
            0..=4 => h.write(&key, format!("{}", e.draw()).as_bytes()),
            5 | 6 => h.delete(&key),
            7 | 8 => h.publish(&key),
            9 => h.unpublish(&key),
            10 => {
                let g = h.delegate(&format!("app/{}/*", e.draw() % 3), e);
                let user = h.metadata.issue(&g.id, &g.issuer_token, e).unwrap();
                if e.draw().is_multiple_of(2) {
                    h.metadata
                        .revoke_user(&g.id, &g.issuer_token, &user.user_id)
                        .unwrap();
                }
                if e.draw().is_multiple_of(3) {
                    h.metadata.revoke_grant(&g.id, &g.issuer_token).unwrap();
                }
            }
            _ => h.retire(),
        }
    }
}
