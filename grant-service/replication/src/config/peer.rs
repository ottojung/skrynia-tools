use super::Result;

#[derive(Clone, Debug)]
pub struct Peer {
    pub name: String,
    pub url: String,
}

pub(super) fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
}

pub fn peers(spec: &str) -> Result<Vec<Peer>> {
    let mut out: Vec<Peer> = Vec::new();
    for item in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, url) = item.split_once('=').ok_or("peer must be NAME=URL")?;
        let url = url.trim_end_matches('/');
        if !valid_name(name)
            || !(url.starts_with("http://") || url.starts_with("https://"))
            || out.iter().any(|p| p.name == name)
        {
            return Err(format!("invalid peer {name}").into());
        }
        out.push(Peer {
            name: name.into(),
            url: url.into(),
        });
    }
    Ok(out)
}
