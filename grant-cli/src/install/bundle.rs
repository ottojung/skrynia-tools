//! Exact shipped admin assets and content-derived immutable release ID.
use super::{assets::ASSETS, hash::hash_file};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub struct Asset {
    pub path: PathBuf,
    pub digest: String,
    pub size: u64,
}
pub struct Bundle {
    pub assets: BTreeMap<&'static str, Asset>,
    pub release: String,
    pub marker: Vec<u8>,
}

impl Bundle {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let mut assets = BTreeMap::new();
        for (source, target) in ASSETS {
            let path = dir.join(source);
            let (size, digest) = hash_file(&path).map_err(|e| format!("read {source}: {e}"))?;
            assets.insert(target, Asset { path, digest, size });
        }
        let rows = assets
            .iter()
            .map(|(name, asset)| (*name, asset.size, &asset.digest))
            .collect::<Vec<_>>();
        let manifest = serde_json::to_vec(&rows).map_err(|e| e.to_string())?;
        let release = hex::encode(Sha256::digest(manifest));
        // Same byte encoding and field order as web-admin release.js.
        let marker = format!(r#"{{"v":1,"schema":"skrynia-static-release-v1","app":"admin","release":"{release}","files":{},"manifest":"{release}"}}"#, assets.len()).into_bytes();
        Ok(Self {
            assets,
            release,
            marker,
        })
    }
}
