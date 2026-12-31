mod source_lints;

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=source_lints");
    println!("cargo:rerun-if-changed=tests");
    println!("cargo:rerun-if-changed=examples");
    println!("cargo:rerun-if-changed=benches");
    println!("cargo:rerun-if-changed=publish-provider");
    println!("cargo:rerun-if-changed=grant-delivery/src");
    println!("cargo:rerun-if-changed=sqlite-provider/src");
    println!("cargo:rerun-if-changed=sqlite-provider/tests");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    source_lints::check(root);
    source_lints::check(&root.join("program0"));
    source_lints::check(&root.join("program-management"));
    source_lints::check(&root.join("program-management-worker"));
    source_lints::check(&root.join("program-repository"));
    source_lints::check(&root.join("native-service"));
    source_lints::check(&root.join("publication-root"));
    source_lints::check(&root.join("grant-cli"));
    source_lints::check(&root.join("sqlite-provider"));
    source_lints::check(&root.join("ram-ffi"));
    source_lints::check(&root.join("grant-delivery"));
    for name in [
        "model",
        "wire",
        "push",
        "database",
        "database-guest",
        "database-host",
        "database-sender",
        "replication",
    ] {
        println!("cargo:rerun-if-changed=grant-service/{name}/src");
        source_lints::check(&root.join("grant-service").join(name));
    }
}
