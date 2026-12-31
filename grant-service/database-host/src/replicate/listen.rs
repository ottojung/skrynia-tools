use super::*;
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};

/// Connections held at once. Others wait, so that nobody can use up the
/// files that the service itself needs.
const CONNECTIONS: usize = 128;
/// How long a connection may wait for a complete request header.
const IDLE: Duration = Duration::from_secs(10);

pub(super) fn listen(shared: Arc<Shared>) -> Result<()> {
    let listener = std::net::TcpListener::bind(shared.config.bind)?;
    listener.set_nonblocking(true)?;
    std::thread::Builder::new()
        .name("replication".into())
        .spawn(move || {
            let served = tokio::runtime::Runtime::new()
                .and_then(|rt| rt.block_on(serve(listener, router(shared))));
            eprintln!("replication endpoint stopped: {served:?}");
            std::process::exit(1);
        })?;
    Ok(())
}

async fn serve(listener: std::net::TcpListener, app: axum::Router) -> std::io::Result<()> {
    let mut listener = tokio::net::TcpListener::from_std(listener)?;
    let permits = Arc::new(tokio::sync::Semaphore::new(CONNECTIONS));
    loop {
        let permit = permits.clone().acquire_owned().await;
        let (stream, _) = axum::serve::Listener::accept(&mut listener).await;
        // Otherwise every small file waits for a delayed acknowledgement.
        let _ = stream.set_nodelay(true);
        let app = TowerToHyperService::new(app.clone());
        tokio::spawn(async move {
            let _permit = permit;
            let mut http = http1::Builder::new();
            http.timer(TokioTimer::new()).header_read_timeout(IDLE);
            // A failed connection concerns only the host that made it.
            let _ = http.serve_connection(TokioIo::new(stream), app).await;
        });
    }
}
