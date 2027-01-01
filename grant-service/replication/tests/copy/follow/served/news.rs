use super::*;
use std::time::{Duration, Instant};

/// A replica that has everything gets its answer with the next change.
#[test]
fn a_waiting_replica_hears_of_a_change_at_once() {
    let a = Host::leader("a");
    store::start_serving(&a.conn()).unwrap();
    let ((_shared, url), http) = (serve(&a), Client::new());
    let ask = |sequence| {
        let asked = seen(a.state().term, sequence, true);
        let begun = Instant::now();
        let answer: Status = send(http.get(format!("{url}/status")).query(&asked))
            .json()
            .unwrap();
        (answer.sequence, begun.elapsed())
    };
    let before = a.state().sequence;
    let (answered, took) = std::thread::scope(|s| {
        let waiting = s.spawn(|| ask(before));
        std::thread::sleep(Duration::from_millis(500));
        a.write("x/1", b"one");
        waiting.join().unwrap()
    });
    assert!(answered > before);
    assert!((500..4000).contains(&took.as_millis()), "{took:?}");
    // One that is behind is not kept waiting.
    assert!(ask(before).1 < Duration::from_secs(2));
}
