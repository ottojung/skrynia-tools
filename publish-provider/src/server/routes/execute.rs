use super::{Arc, Bytes, HttpState, StatusCode, abi};

pub(super) async fn run(
    state: Arc<HttpState>,
    body: Bytes,
    publish: bool,
) -> Result<Vec<u8>, StatusCode> {
    let [base, generation, length, capacity] = abi::decode(&body).ok_or(StatusCode::BAD_REQUEST)?;
    if length > 4096 || capacity != 4 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let length = length as usize;
    let result = tokio::task::spawn_blocking(move || {
        let ram = state.ram()?;
        let span = skrynia_ram_ffi::span(length, 4)?;
        ram.with_range(base, span, |cells| {
            skrynia_ram_ffi::call(cells, generation, length, 4, |path, _| {
                let locked = state
                    .publication
                    .acquire()
                    .map_err(|_| "publication lock")?;
                let outcome = if publish {
                    locked.publish(path, path)
                } else {
                    locked.unpublish(path)
                };
                let code = outcome.map_err(|_| "publication outcome unknown")?;
                Ok(code.to_le_bytes().to_vec())
            })
        })
        .map_err(str::to_owned)?
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(abi::encode(result))
}
