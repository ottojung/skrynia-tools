use skrynia_publish_provider::abi;
#[test]
fn exact_typed_i64_wire() {
    let mut body = vec![1, 4];
    let values = [42, 1, 17, 4u64];
    for n in values {
        body.push(0x40);
        body.extend(n.to_le_bytes());
    }
    assert_eq!(abi::decode(&body), Some(values));
    assert_eq!(abi::encode(4), vec![1, 1, 0x40, 4, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(abi::decode(&body[..37]), None);
    body[2] = 0x32;
    assert_eq!(abi::decode(&body), None);
}
#[test]
fn discovery_is_exact() {
    assert_eq!(
        abi::syscalls_list(),
        serde_json::json!({"functions":[
            {"name":"publish","params":["i64","i64","i64","i64"],"results":["i64"]},
            {"name":"unpublish","params":["i64","i64","i64","i64"],"results":["i64"]}
        ]})
    );
}
