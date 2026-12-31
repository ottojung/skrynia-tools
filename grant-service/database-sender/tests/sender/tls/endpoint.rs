use super::certificates::certificates;
use super::*;

pub struct Endpoint {
    pub dir: tempfile::TempDir,
    child: Child,
    pub port: u16,
}

impl Endpoint {
    pub fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        certificates(dir.path());
        let child = Command::new("python3")
            .args(["-u", "-c", include_str!("endpoint.py")])
            .arg(dir.path())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut endpoint = Self {
            dir,
            child,
            port: 0,
        };
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Ok(port) = fs::read_to_string(endpoint.dir.path().join("port"))
                && let Ok(port) = port.parse()
            {
                endpoint.port = port;
                return endpoint;
            }
            assert!(endpoint.child.try_wait().unwrap().is_none());
            thread::sleep(Duration::from_millis(20));
        }
        panic!("TLS fixture did not listen");
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
