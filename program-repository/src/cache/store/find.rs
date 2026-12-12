use super::{Entry, Memory, ProgramId, bucket, cell};

pub(super) fn find(
    ram: &mut impl Memory,
    id: &ProgramId,
    capacity: u32,
) -> Result<(Option<Entry>, Option<Entry>), i32> {
    let mut next = cell::read(ram, bucket(id))?;
    let mut reusable: Option<Entry> = None;
    while next != 0 {
        let entry = Entry::read(ram, next)?;
        if entry.live && entry.id == *id {
            return Ok((Some(entry), reusable));
        }
        if !entry.live
            && entry.capacity >= capacity
            && reusable.is_none_or(|old| entry.capacity < old.capacity)
        {
            reusable = Some(entry);
        }
        next = entry.next;
    }
    Ok((None, reusable))
}
