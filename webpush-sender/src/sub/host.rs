use super::{Error, Result};

pub struct Authority {
    pub host: String,
    pub port: u16,
}

pub fn parse(authority: &str) -> Result<Authority> {
    if authority.is_empty() || authority.contains('@') || authority.contains('[') {
        return Err(Error::Ssrf("authority"));
    }
    let (host, port) = authority.rsplit_once(':').unwrap_or((authority, "443"));
    let port: u16 = port.parse().map_err(|_| Error::Ssrf("port"))?;
    if port == 0 {
        return Err(Error::Ssrf("port"));
    }
    if host.is_empty() || host.len() > 253 || host.starts_with('.') || host.ends_with('.') {
        return Err(Error::Ssrf("host"));
    }
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return Err(Error::Ssrf("host-chars"));
    }
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Err(Error::Ssrf("ip-literal"));
    }
    // reqwest/Url folds case and accepts IPv4 aliases ("2130706433", "127.1",
    // "0x7f000001"). Url turns those into IP literals, which hyper connects to
    // directly, bypassing the pinned override and the NoDns resolver.
    let host = host.to_ascii_lowercase();
    let url = reqwest::Url::parse(&format!("https://{host}/")).map_err(|_| Error::Ssrf("host"))?;
    if url
        .host_str()
        .is_some_and(|h| h.parse::<std::net::IpAddr>().is_ok())
    {
        return Err(Error::Ssrf("ip-literal"));
    }
    Ok(Authority { host, port })
}
