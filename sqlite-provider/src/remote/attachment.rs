use super::{Arc, Provider, Ram};

impl Provider {
    pub(super) fn discover(&self) -> Result<(), String> {
        let mut guard = self.ram.lock().map_err(|_| "RAM attachment lock")?;
        if guard.is_none() {
            *guard = Some(Arc::new(Ram::attach(&self.dir).map_err(|e| e.to_string())?));
        }
        guard
            .as_ref()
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
