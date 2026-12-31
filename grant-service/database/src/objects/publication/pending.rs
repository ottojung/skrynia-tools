use super::*;

/// A link that may not match its row. No row means it must not be public.
#[derive(Debug, PartialEq, Eq)]
pub struct Pending {
    pub key: String,
    pub revert: bool,
    pub version: Option<String>,
}

impl<E: Executor> Metadata<E> {
    pub fn pending_publications(&self, batch: usize, skip: usize) -> Result<Vec<Pending>> {
        let integer = |n| i64::try_from(n).map_err(|_| Error::Database);
        let params = vec![
            Cell::Integer(integer(batch)?),
            Cell::Integer(integer(skip)?),
        ];
        let mut p = Plan::new(Mode::Read);
        p.output_capacity(skrynia_sqlite_provider::MAX_FRAME);
        // Withdrawals first: they may free a directory name.
        p.add(
            "SELECT n.key,n.revert,b.version FROM publication_pending n
            LEFT JOIN publications b ON b.key=n.key
            ORDER BY b.version IS NOT NULL,n.key LIMIT ?1 OFFSET ?2",
            params,
        );
        let r = p.run(&self.executor)?;
        r[0].rows.iter().map(|row| pending(row)).collect()
    }
}

fn pending(row: &[Cell]) -> Result<Pending> {
    let [key, revert, version] = row else {
        return Err(Error::Database);
    };
    Ok(Pending {
        key: text(key)?,
        revert: number(revert)? == 1,
        version: optional_text(version)?,
    })
}
