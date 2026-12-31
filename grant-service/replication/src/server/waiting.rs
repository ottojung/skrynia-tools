use super::*;
use std::{fs::File, time::Duration};
use tokio::io::{AsyncWriteExt, DuplexStream, duplex};
use tokio_util::io::ReaderStream;

type Built = std::result::Result<Option<File>, Failure>;

/// Send a space now and then while a long batch is built, so that the other
/// host can tell this from a leader that hangs.
pub(super) fn waiting(work: impl Future<Output = Built> + Send + 'static) -> Response {
    let (to, from) = duplex(64 * 1024);
    tokio::spawn(send(work, to));
    Body::from_stream(ReaderStream::with_capacity(from, 64 * 1024)).into_response()
}

async fn send(work: impl Future<Output = Built>, mut to: DuplexStream) -> std::io::Result<()> {
    let mut work = Box::pin(work);
    let built = loop {
        match tokio::time::timeout(Duration::from_secs(10), &mut work).await {
            Ok(built) => break built,
            Err(_) => to.write_all(b" ").await?,
        }
    };
    match built {
        Ok(None) => (),
        Ok(Some(file)) => {
            tokio::io::copy(&mut tokio::fs::File::from_std(file), &mut to).await?;
        }
        Err((_, reason)) => to.write_all(reason.as_bytes()).await?,
    }
    Ok(())
}
