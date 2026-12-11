//! Disposable CA and SAN-bound server certificate in a unique temp directory.
mod ca;
mod leaf_csr;
mod leaf_sign;
mod run;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct Materials {
    pub ca_der: Vec<u8>,
    pub cert_der: Vec<u8>,
    pub key_pk8: Vec<u8>,
    dir: PathBuf,
}

impl Materials {
    pub fn new(host: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "wps-tls-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let p = |n: &str| dir.join(n).to_str().unwrap().to_owned();
        let ca = ca::make(&p);
        let (csr, ext) = leaf_csr::make(&p, host);
        let (cert_der, key_pk8) = leaf_sign::make(&p, &ca, &csr, &ext);
        Self {
            ca_der: fs::read(ca.der).unwrap(),
            cert_der,
            key_pk8,
            dir,
        }
    }
}

impl Drop for Materials {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
