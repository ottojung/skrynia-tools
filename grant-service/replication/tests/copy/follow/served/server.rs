use super::*;
use skrynia_grant_replication::config::*;
use std::{net::SocketAddr, sync::Arc};

pub fn shared(h: &Host, name: &str, others: &str, bind: SocketAddr) -> Shared {
    Shared {
        config: Config {
            name: name.into(),
            peers: peers(others).unwrap(),
            bind,
            secret: SECRET.into(),
            poll_ms: 100,
            limit: Limit::default(),
        },
        database: h.path("grant.db"),
        versions: h.path("versions"),
        stage: h.path("stage"),
        drained: false.into(),
        holds: Default::default(),
        superseded: || panic!("nothing else leads"),
    }
}

/// The leader's real endpoint. It ends with the test process.
pub fn serve(a: &Host) -> (Arc<Shared>, String) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let bind = listener.local_addr().unwrap();
    let shared = Arc::new(shared(a, "a", "b=http://b", bind));
    let app = router(shared.clone());
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            axum::serve(listener, app).await.unwrap();
        });
    });
    (shared, format!("http://{bind}"))
}
