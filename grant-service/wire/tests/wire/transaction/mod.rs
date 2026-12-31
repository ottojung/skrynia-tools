use super::*;

mod commit;
mod denial;
fn child(s: &mut Service) -> (String, String, String) {
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let h = json!({"v":1,"op":"delegate","token":s.token,"locations":"feedback.*",
        "operations":["create"],"maxBytes":3000,"maxObjects":1});
    let grant = s.call(h, &[], true).0;
    let id = text(&grant["result"]["id"]);
    let issuer = text(&grant["result"]["issuerToken"]);
    let h = json!({"v":1,"op":"issueToken","token":issuer,"id":id});
    let token = text(&s.call(h, &[], true).0["result"]["userToken"]);
    (id, issuer, token)
}
