use super::{PublicationRoots, Roots, check, directory::open_dir, mounts};
use std::{os::fd::OwnedFd, path::Path};

pub fn open(requests: &Path, disk: &Path, nginx: &Path, staging: &Path) -> Result<Roots, String> {
    let (requests, publication) = checked(Some(requests), disk, nginx, staging)?;
    Ok(Roots {
        requests: requests.ok_or("missing mailbox")?,
        publication,
    })
}

pub fn open_publication(
    disk: &Path,
    nginx: &Path,
    staging: &Path,
) -> Result<PublicationRoots, String> {
    Ok(checked(None, disk, nginx, staging)?.1)
}

fn checked(
    requests: Option<&Path>,
    disk: &Path,
    nginx: &Path,
    staging: &Path,
) -> Result<(Option<OwnedFd>, PublicationRoots), String> {
    let requests = requests.map(open_dir).transpose()?;
    let (disk, disk_abs) = open_dir(disk)?;
    let (nginx, nginx_abs) = open_dir(nginx)?;
    let (staging, stage_abs) = open_dir(staging)?;
    let mut all: Vec<(&OwnedFd, &Path)> = vec![
        (&disk, &disk_abs),
        (&nginx, &nginx_abs),
        (&staging, &stage_abs),
    ];
    if let Some((fd, path)) = &requests {
        all.push((fd, path));
    }
    check::roots(&all)?;
    mounts::common([&disk, &nginx, &staging])?;
    Ok((
        requests.map(|(fd, _)| fd),
        PublicationRoots {
            disk,
            nginx,
            staging,
        },
    ))
}
