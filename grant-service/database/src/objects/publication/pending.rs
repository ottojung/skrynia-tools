use super::*;

/// A link that may not match its row. No row means it must not be public.
#[derive(Debug, PartialEq, Eq)]
pub struct Pending {
    pub key: String,
    pub revert: bool,
    pub version: Option<String>,
    pub attempt: i64,
}

impl<E: Executor> Metadata<E> {
    /// The next pending withdrawals, or the next pending links, after a key.
    pub fn pending_publications(
        &self,
        batch: usize,
        withdrawn: bool,
        after: &str,
    ) -> Result<Vec<Pending>> {
        let batch = i64::try_from(batch).map_err(|_| Error::Database)?;
        let params = vec![
            Cell::Integer(batch),
            Cell::Integer(withdrawn.into()),
            cell(after),
        ];
        let mut p = Plan::new(Mode::Read);
        p.output_capacity(skrynia_sqlite_provider::MAX_FRAME);
        p.add(
            "SELECT n.key,n.revert,b.version,n.attempt FROM publication_pending n
            LEFT JOIN publications b ON b.key=n.key
            WHERE n.key>?3 AND (b.version IS NULL)=?2 ORDER BY n.key LIMIT ?1",
            params,
        );
        let r = p.run(&self.executor)?;
        r[0].rows.iter().map(|row| pending(row)).collect()
    }
}

fn pending(row: &[Cell]) -> Result<Pending> {
    let [key, revert, version, Cell::Integer(attempt)] = row else {
        return Err(Error::Database);
    };
    Ok(Pending {
        key: text(key)?,
        revert: number(revert)? == 1,
        version: optional_text(version)?,
        attempt: *attempt,
    })
}
