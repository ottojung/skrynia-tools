use super::Error;
use std::{fs::canonicalize, path::PathBuf};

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

    pub fn check_separation(&self) -> Result<(), Error> {
        let exposed = canonicalize(&self.public)?;
        for p in [&self.ram, &self.user, &self.operator, &self.stage] {
            let private = canonicalize(p)?;
            if private.starts_with(&exposed) || exposed.starts_with(&private) {
                return Err("public root overlaps private storage".into());
            }
        }
        let db = canonicalize(&self.database)?;
        for p in [&self.public, &self.stage, &self.ram, &self.versions] {
            if db.starts_with(canonicalize(p)?) {
                return Err("database must be outside all publication roots".into());
            }
        }
        Ok(())
    }
}
