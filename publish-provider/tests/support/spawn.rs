use std::{
    path::Path,
    process::{Child, Command, Stdio},
};
pub(super) fn provider(port: u16, ram: &Path, disk: &Path, nginx: &Path, staging: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_skrynia-publish-provider"))
        .env("PUBLICATION_PROVIDER_BIND", format!("127.0.0.1:{port}"))
        .env("SKRYNIA_RAM_DIR", ram)
        .env("PATH_TO_SKRYNIA_DISK", disk)
        .env("PATH_TO_NGINX_SKRYNIA_ROOT", nginx)
        .env("PATH_TO_PUBLICATION_STAGE", staging)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn provider")
}
