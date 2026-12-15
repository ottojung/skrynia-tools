use super::{Arc, Bytes, Provider, StatusCode, publication, shared, wire};

pub(super) enum Operation {
    Batch,
    Publish,
}
pub(super) async fn run(
    state: Arc<Provider>,
    body: Bytes,
    operation: Operation,
) -> Result<Vec<u8>, StatusCode> {
    let [base, generation, length, capacity] =
        wire::decode(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    let length = usize::try_from(length).map_err(|_| StatusCode::BAD_REQUEST)?;
    let capacity = usize::try_from(capacity).map_err(|_| StatusCode::BAD_REQUEST)?;
    let result = tokio::task::spawn_blocking(move || {
        let ram = state.ram()?;
        shared::call(
            &ram,
            base,
            generation,
            length,
            capacity,
            |input, cap| match operation {
                Operation::Batch => state
                    .database
                    .transact(input, cap)
                    .map_err(|_| "SQL provider failure".to_owned()),
                Operation::Publish => {
                    publication::execute(&state.database, &state.publication, input, cap)
                }
            },
        )
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(wire::encode(result))
}
