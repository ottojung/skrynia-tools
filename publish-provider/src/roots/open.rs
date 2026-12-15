use super::{PublicationRoots, check, directory::open_dir, mounts};
use std::path::Path;

pub fn open_publication(
    disk: &Path,
    nginx: &Path,
    staging: &Path,
) -> Result<PublicationRoots, String> {
    let (disk, disk_abs) = open_dir(disk)?;
    let (nginx, nginx_abs) = open_dir(nginx)?;
    let (staging, stage_abs) = open_dir(staging)?;
    check::roots(&[
        (&disk, &disk_abs),
        (&nginx, &nginx_abs),
        (&staging, &stage_abs),
    ])?;
    mounts::common([&disk, &nginx, &staging])?;
    Ok(PublicationRoots {
        disk,
        nginx,
        staging,
    })
}
