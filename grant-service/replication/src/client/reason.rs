/// The error with its causes, which say what kind of failure it is.
pub(super) fn reason(e: reqwest::Error) -> String {
    let (mut text, mut next) = (e.to_string(), std::error::Error::source(&e));
    while let Some(cause) = next {
        text = format!("{text}: {cause}");
        next = cause.source();
    }
    text
}
