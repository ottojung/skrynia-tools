use libskrynia::{Syscalls, boot::Kernel};
use skrynia_sqlite_provider::{Database, shared, sql_batch};

pub(super) fn run(
    root: &std::path::Path,
    db: Database,
    batch: serde_json::Value,
    bad_range: bool,
) -> Result<Vec<u8>, String> {
    let request = serde_json::to_vec(&batch).unwrap();
    let wat = super::wasm::module(request.len());
    let fixture = tempfile::tempdir_in(root).unwrap();
    let p = fixture.path();
    std::fs::create_dir(p.join("op")).unwrap();
    std::fs::create_dir(p.join("user")).unwrap();
    std::fs::write(p.join("root.wasm"), wat::parse_str(wat).unwrap()).unwrap();
    let kernel = Kernel::start_with_syscalls(
        &p.join("root.wasm"),
        &p.join("op"),
        &p.join("user"),
        Syscalls::optimized([sql_batch(db).unwrap()]).unwrap(),
    )?;
    let size = if bad_range {
        shared::HEADER + request.len()
    } else {
        shared::HEADER + request.len() + 4096
    };
    kernel.ram().truncate(size as i64, size as i64).unwrap();
    kernel.ram().write(1, &1u64.to_le_bytes()).unwrap();
    kernel.ram().write(shared::HEADER as u64, &request).unwrap();
    kernel.ram().write_byte(0, shared::READY).unwrap();
    let reply = kernel.invoke(b"").map_err(|e| format!("{e:?}"))?;
    let length = i64::from_le_bytes(reply.try_into().unwrap()) as usize;
    let mut output = vec![0; length];
    assert_eq!(
        kernel
            .ram()
            .read((shared::HEADER + request.len()) as u64, &mut output)
            .unwrap(),
        length
    );
    Ok(output)
}
