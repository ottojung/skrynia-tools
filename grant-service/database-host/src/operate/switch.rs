use super::*;

pub fn switch(db: &Path, to: &str) -> Outcome {
    let (conn, h, known) = command(db)?;
    store::hand_over(&conn, to).map_err(|e| e.to_string())?;
    let position = known.iter().find(|k| k.name == to).and_then(|k| k.sequence);
    println!(
        "Handing over to {to}, which lacks {} changes. When its status says leader, start its kernel and move the public address there. To call this off, run resume here.",
        h.sequence - position.unwrap_or(0)
    );
    Ok(())
}
