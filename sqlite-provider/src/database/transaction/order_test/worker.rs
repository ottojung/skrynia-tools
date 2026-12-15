use super::*;

pub(super) fn publish(
    db: Database,
    state: Arc<State>,
) -> (
    mpsc::Receiver<Result<Vec<u8>, String>>,
    thread::JoinHandle<()>,
) {
    let request = serde_json::to_vec(&json!({
        "batch":{"mode":"read","statements":[
            {"sql":"SELECT 1 FROM authority WHERE allowed=1","expect_rows":1},
            {"sql":"SELECT 'version-a'"}
        ]},
        "destination":"item","action":{"Publish":{"source_step":1}}
    }))
    .unwrap();
    let (started_send, started_recv) = mpsc::channel();
    let (send, recv) = mpsc::channel();

    let worker = thread::spawn(move || {
        started_send.send(()).unwrap();
        send.send(publication::execute(&db, &state, &request, 4096))
            .unwrap();
    });
    started_recv.recv_timeout(Duration::from_secs(2)).unwrap();
    (recv, worker)
}
