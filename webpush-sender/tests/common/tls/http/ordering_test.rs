//! A bounded response cannot be delivered before its request is recorded.
use super::{ReplyPlan, exchange};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn request_is_visible_while_response_write_is_blocked() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        // The HTTP response headers alone exceed 33 bytes. After reading just
        // one byte, the server still cannot have finished its 32-byte pipe.
        let (server, mut client) = tokio::io::duplex(32);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let task =
            tokio::spawn(
                async move { exchange(server, &ReplyPlan::status(201), &log, None).await },
            );
        tokio::time::timeout(Duration::from_secs(2), async {
            client
                .write_all(b"POST / HTTP/1.1\r\nContent-Length: 1\r\n\r\nx")
                .await
                .unwrap();
            let mut first = [0];
            client.read_exact(&mut first).await.unwrap();
            assert_eq!(first, [b'H']);
        })
        .await
        .unwrap();
        assert!(!task.is_finished(), "the response is still blocked");
        assert_eq!(seen.lock().unwrap().len(), 1);
        task.abort();
        let _ = task.await;
    });
}
