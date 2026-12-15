use super::{Fixture, client};
use std::sync::atomic::Ordering::Relaxed;
pub fn args(values: [u64; 4]) -> Vec<u8> {
    let mut body = vec![1, 4];
    for value in values {
        body.push(0x40);
        body.extend(value.to_le_bytes());
    }
    body
}
pub fn prepare(f: &Fixture, path: &[u8]) -> (u64, Vec<u8>) {
    let base = f.next.fetch_add(8192, Relaxed);
    f.ram.write(base + 1, &1u64.to_le_bytes()).unwrap();
    f.ram.write(base + 9, path).unwrap();
    f.ram.write_byte(base, skrynia_ram_ffi::READY).unwrap();
    (base, args([base, 1, path.len() as u64, 4]))
}
pub fn post(f: &Fixture, name: &str, body: Vec<u8>) -> reqwest::blocking::Response {
    client()
        .post(format!("{}/{name}", f.base))
        .body(body)
        .send()
        .unwrap()
}
pub fn code(f: &Fixture, name: &str, path: &[u8]) -> u32 {
    let (base, body) = prepare(f, path);
    let response = post(f, name, body);
    assert_eq!(response.status(), 200);
    assert_eq!(
        &response.bytes().unwrap()[..],
        &skrynia_publish_provider::abi::encode(4)
    );
    let mut out = [0; 4];
    f.ram.read(base + 9 + path.len() as u64, &mut out).unwrap();
    assert_eq!(f.ram.read_byte(base), Ok(skrynia_ram_ffi::COMPLETE));
    u32::from_le_bytes(out)
}
