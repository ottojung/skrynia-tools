use super::{Arc, Mutex, PathBuf, PublicationRoots, Ram, fs};

pub(super) struct HttpState {
    pub(super) publication: fs::State,
    dir: PathBuf,
    ram: Mutex<Option<Arc<Ram>>>,
}
impl HttpState {
    pub(super) fn new(roots: PublicationRoots, dir: PathBuf) -> Self {
        Self {
            publication: fs::State {
                roots,
                lock: Mutex::new(()),
            },
            dir,
            ram: Mutex::new(None),
        }
    }
    pub(super) fn discover(&self) -> Result<(), String> {
        let mut ram = self.ram.lock().map_err(|_| "RAM attachment lock")?;
        if ram.is_none() {
            *ram = Some(Arc::new(Ram::attach(&self.dir).map_err(|e| e.to_string())?));
        }
        ram.as_ref()
            .unwrap()
            .with_range(0, 0, |_| ())
            .map_err(str::to_owned)
    }
    pub(super) fn ram(&self) -> Result<Arc<Ram>, String> {
        self.ram
            .lock()
            .map_err(|_| "RAM attachment lock".to_owned())?
            .clone()
            .ok_or("RAM not discovered".into())
    }
}
