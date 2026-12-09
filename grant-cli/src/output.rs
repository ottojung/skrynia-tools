//! CLI result reporting; secrets never reach stored output.
use super::dispatch::Output;
use std::collections::BTreeMap;

pub fn finish((code, output): (i32, Output)) -> i32 {
    match output {
        Output::Text(line) => println!("{line}"),
        Output::Saved { path, bytes, note } => return store(path.as_ref(), &bytes, note, code),
    }
    code
}

fn store(path: &std::path::Path, bytes: &[u8], note: String, code: i32) -> i32 {
    match std::fs::write(path, bytes) {
        Ok(()) => {
            println!("{note}");
            code
        }
        Err(e) => {
            eprintln!("unknown outcome: {e}");
            2
        }
    }
}

pub fn local_config(endpoint: &str, program: &str) -> Vec<u8> {
    let value = serde_json::json!({"endpoint": endpoint, "programId": program});
    serde_json::to_vec_pretty(&value).unwrap_or_default()
}

fn required(flags: &BTreeMap<String, String>, name: &str) -> Result<String, String> {
    flags
        .get(name)
        .cloned()
        .ok_or(format!("--{name} is required"))
}

fn local_args(flags: &BTreeMap<String, String>) -> Result<(String, String, String), String> {
    Ok((
        required(flags, "dir")?,
        required(flags, "endpoint")?,
        required(flags, "program-id")?,
    ))
}

pub fn init_local(flags: &BTreeMap<String, String>) -> i32 {
    let (dir, endpoint, program) = match local_args(flags) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid input: {e}");
            return 3;
        }
    };
    let path = std::path::Path::new(&dir).join("grant-admin.json");
    let note = format!("wrote {}", path.display());
    store(&path, &local_config(&endpoint, &program), note, 0)
}
