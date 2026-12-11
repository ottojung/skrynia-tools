//! Minimal HTTP/1.1 exchange over an established TLS stream.
mod parse;
mod read;
mod response;

pub use super::ReplyPlan;
pub use super::Seen;
use std::io;
use tokio::io::{AsyncRead, AsyncWrite};

pub async fn exchange<S>(
    mut stream: S,
    plan: &ReplyPlan,
    out: &std::sync::Mutex<Vec<Seen>>,
    sni: Option<String>,
) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (head, body) = read::request(&mut stream).await?;
    out.lock().unwrap().push(parse::parse(&head, body, sni));
    response::write(&mut stream, plan).await
}
