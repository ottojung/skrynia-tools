use super::{Fixture, IoFailure, PushRequest, PushTransport, Reply};
use std::{
    fs,
    net::{IpAddr, Ipv4Addr},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use webpush_sender::push::HttpsTransport;

struct Endpoint {
    dir: tempfile::TempDir,
    child: Child,
    port: u16,
}

fn openssl(dir: &Path, args: &[&str]) {
    assert!(
        Command::new("openssl")
            .current_dir(dir)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
}

fn certificates(dir: &Path) {
    openssl(
        dir,
        &[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-keyout",
            "ca.key",
            "-out",
            "ca.pem",
            "-subj",
            "/CN=Disposable Test CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
        ],
    );
    openssl(
        dir,
        &["x509", "-in", "ca.pem", "-outform", "DER", "-out", "ca.der"],
    );
    openssl(
        dir,
        &[
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "leaf.key",
            "-out",
            "leaf.csr",
            "-subj",
            "/CN=example.com",
        ],
    );
    fs::write(dir.join("leaf.ext"), "subjectAltName=DNS:example.com\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n").unwrap();
    openssl(
        dir,
        &[
            "x509",
            "-req",
            "-in",
            "leaf.csr",
            "-CA",
            "ca.pem",
            "-CAkey",
            "ca.key",
            "-CAcreateserial",
            "-days",
            "1",
            "-extfile",
            "leaf.ext",
            "-out",
            "leaf.pem",
        ],
    );
}

impl Endpoint {
    fn start() -> Self {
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

/// The sender resolves and validates a global target as usual. Only this
/// test wrapper substitutes a loopback pin after validation; the real TLS
/// adapter still checks the original certificate identity, SNI and Host.
struct Loopback(HttpsTransport);
impl PushTransport for Loopback {
    fn send(&self, req: &PushRequest) -> Result<Reply, IoFailure> {
        assert_eq!(req.host, "example.com");
        assert_eq!(req.ip, IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)));
        let mut local = req.clone();
        local.ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        self.0.send(&local)
    }
}

#[test]
fn database_outbox_real_tls_retry_ack_and_retirement() {
    let endpoint = Endpoint::start();
    let ca = fs::read(endpoint.dir.path().join("ca.der")).unwrap();
    let transport = Loopback(HttpsTransport::for_test(&ca, endpoint.port, 3000));
    let f = Fixture::new();
    f.write("board/one");
    assert_eq!(f.run(&transport, 1000).retried, 1);
    assert_eq!(f.run(&transport, 1999).due, 0);
    assert_eq!(f.run(&transport, 2000).acked, 1);
    assert_eq!(f.run(&transport, 3000).due, 0);
    f.write("board/two");
    assert_eq!(f.run(&transport, 4000).retired, 1);
    f.write("board/three");
    assert_eq!(f.run(&transport, 5000).due, 0);
    assert_eq!(
        fs::read_to_string(endpoint.dir.path().join("seen.json")).unwrap(),
        "[503, 201, 410]"
    );
}
