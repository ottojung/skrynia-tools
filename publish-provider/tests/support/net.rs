//! Real HTTP client helpers shared by integration tests.

use reqwest::blocking::Client;
use std::time::Duration;

pub fn client() -> Client {
    Client::builder().no_proxy().build().expect("http client")
}

pub fn wait_ready(base: &str) {
    for _ in 0..100 {
        if client()
            .get(format!("{base}/syscalls_list"))
            .send()
            .is_ok_and(|r| r.status() == 200)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("provider did not start");
}
