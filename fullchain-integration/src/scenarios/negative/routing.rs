use crate::Kernel;
pub fn run(art: &std::path::Path, tmp: &std::path::Path) -> Vec<String> {
    let k = Kernel::start(art, &tmp.join("k")).expect("kernel");
    let url = format!("http://127.0.0.1:{}/", k.port);
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    for body in [vec![], vec![0; 31], vec![0; 32]] {
        let result = client
            .post(&url)
            .header("Content-Type", "application/octet-stream")
            .body(body)
            .send()
            .unwrap();
        assert!(!result.status().is_success());
    }
    vec!["neg_program_id_unknown_and_truncated=denied".into()]
}
