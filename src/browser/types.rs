use super::wire::{ProgramId, native::Capabilities};
use url::Url;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct BrowserClient {
    pub(super) endpoint: Url,
    pub(super) program_id: ProgramId,
    pub(super) caps: Capabilities,
}
#[wasm_bindgen]
impl BrowserClient {
    #[wasm_bindgen(constructor)]
    pub fn new(
        url: &str,
        program_id: String,
        read: String,
        write: Option<String>,
    ) -> Result<BrowserClient, JsValue> {
        let endpoint = Url::parse(url).map_err(|_| JsValue::from_str("invalid endpoint"))?;
        let loopback = matches!(
            endpoint.host_str(),
            Some("localhost" | "127.0.0.1" | "[::1]")
        );
        if !(endpoint.scheme() == "https" || (loopback && endpoint.scheme() == "http"))
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
        {
            return Err(JsValue::from_str("invalid endpoint"));
        }
        let caps = Capabilities::new(&read, write.as_deref()).map_err(super::error)?;
        Ok(Self {
            endpoint,
            program_id: ProgramId::from_hex(&program_id).map_err(super::error)?,
            caps,
        })
    }
}
