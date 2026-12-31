use super::*;

pub(super) fn listen(shared: Arc<Shared>) -> Result<()> {
    let listener = std::net::TcpListener::bind(shared.config.bind)?;
    listener.set_nonblocking(true)?;
    std::thread::Builder::new()
        .name("replication".into())
        .spawn(move || {
            let served = tokio::runtime::Runtime::new().and_then(|rt| {
                rt.block_on(async {
                    let listener = tokio::net::TcpListener::from_std(listener)?;
                    axum::serve(limit::Limited::new(listener), router(shared)).await
                })
            });
            eprintln!("replication endpoint stopped: {served:?}");
            std::process::exit(1);
        })?;
    Ok(())
}
