//! Claim first; seal last; activate by a single digest CAS.
use super::{Bundle, Writer};

type Failure = (i32, String);
const ROOT: &str = "apps/admin";

pub fn install(writer: &Writer<'_>, bundle: &Bundle) -> Result<&'static str, Failure> {
    let prefix = format!("{ROOT}/releases/{}", bundle.release);
    let claim = format!("{prefix}/manifest.json");
    let ready = format!("{prefix}/ready.json");
    let marker_sha = writer.digest(&bundle.marker);
    // Reject a different stable bootstrap before publishing release assets.
    for (target, source) in [
        ("bootstrap.js", "app_bootstrap.js"),
        ("index.html", "app_bootstrap.html"),
    ] {
        writer.check_if_exists(&format!("{ROOT}/{target}"), &bundle.assets[source].digest)?;
    }
    if writer.current(&ready)?.is_none() {
        writer.ensure_bytes(&claim, &bundle.marker)?;
        if writer.current(&ready)?.is_none() {
            for (name, asset) in &bundle.assets {
                writer.ensure_file(&format!("{prefix}/{name}"), &asset.path, &asset.digest)?;
            }
            writer.ensure_bytes(&ready, &bundle.marker)?;
        }
    }
    // Verify a sealed release; never repair or replace its contents.
    writer.verify(&claim, &marker_sha)?;
    writer.verify(&ready, &marker_sha)?;
    for (name, asset) in &bundle.assets {
        writer.verify(&format!("{prefix}/{name}"), &asset.digest)?;
    }
    for (target, source) in [
        ("bootstrap.js", "app_bootstrap.js"),
        ("index.html", "app_bootstrap.html"),
    ] {
        let asset = &bundle.assets[source];
        writer.ensure_file(&format!("{ROOT}/{target}"), &asset.path, &asset.digest)?;
    }
    let active = format!(r#"{{"release":"{}"}}"#, bundle.release);
    writer.activate(&format!("{ROOT}/active.json"), active.as_bytes())
}
