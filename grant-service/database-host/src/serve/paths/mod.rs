use super::{Error, Local};
use skrynia_publish_provider::{State, roots};
use std::{fs::canonicalize, path::PathBuf, sync::Arc};

mod separation;

fn path(name: &str) -> Result<PathBuf, Error> {
    Ok(PathBuf::from(
        std::env::var_os(name).ok_or_else(|| format!("{name} is required"))?,
    ))
}

pub(super) struct Paths {
    pub database: PathBuf,
    pub public: PathBuf,
    pub stage: PathBuf,
    pub ram: PathBuf,
    pub versions: PathBuf,
    user: PathBuf,
    operator: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self, Error> {
        let user = path("SKRYNIA_USER_DIR")?;
        Ok(Self {
            database: path("SKRYNIA_GRANT_DATABASE")?,
            public: path("PATH_TO_NGINX_SKRYNIA_ROOT")?,
            stage: path("PATH_TO_PUBLICATION_STAGE")?,
            ram: path("SKRYNIA_RAM_DIR")?,
            versions: user.join("grant-service/versions"),
            user,
            operator: path("SKRYNIA_OPERATOR_DIR")?,
        })
    }

    /// Open the publication roots. Returns the RAM directory separately.
    pub fn open(self) -> Result<(PathBuf, Local), Error> {
        let roots = roots::open_publication(&self.versions, &self.public, &self.stage)?;
        let local = Local {
            path: canonicalize(self.database)?,
            versions: self.versions,
            public: self.public,
            stage: self.stage,
            links: Arc::new(State {
                roots,
                lock: Default::default(),
            }),
        };
        Ok((self.ram, local))
    }
}
