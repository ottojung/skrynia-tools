use super::Arc;
use std::{io, net::SocketAddr, pin::Pin, task};
use tokio::{io::*, net::*, sync::*};

mod stream;

/// Connections held at once. Others wait, so that nobody can use up the
/// files that the service itself needs.
const CONNECTIONS: usize = 128;

pub(super) struct Limited(TcpListener, Arc<Semaphore>);
pub(super) struct Held(TcpStream, #[allow(dead_code)] OwnedSemaphorePermit);

impl Limited {
    pub(super) fn new(listener: TcpListener) -> Self {
        Self(listener, Arc::new(Semaphore::new(CONNECTIONS)))
    }
}

impl axum::serve::Listener for Limited {
    type Io = Held;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Held, SocketAddr) {
        let permit = self.1.clone().acquire_owned().await.expect("never closed");
        let (stream, from) = axum::serve::Listener::accept(&mut self.0).await;
        // Otherwise every small file waits for a delayed acknowledgement.
        let _ = stream.set_nodelay(true);
        (Held(stream, permit), from)
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.local_addr()
    }
}
