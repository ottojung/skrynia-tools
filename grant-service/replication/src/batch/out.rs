use super::*;
use std::io::{BufWriter, Write};

pub(super) struct Out<W: Write> {
    file: BufWriter<W>,
    count: u64,
}

impl<W: Write> Out<W> {
    pub(super) fn new(out: W) -> Self {
        Self {
            file: BufWriter::new(out),
            count: 0,
        }
    }

    pub(super) fn line(&mut self, value: &impl Serialize) -> Result<()> {
        serde_json::to_writer(&mut self.file, value)?;
        self.file.write_all(b"\n")?;
        Ok(())
    }

    pub(super) fn row(
        &mut self,
        t: &str,
        k: String,
        s: Option<i64>,
        r: Option<Vec<Value>>,
    ) -> Result<()> {
        self.count += 1;
        self.line(&Line::Row {
            t: t.into(),
            k,
            s,
            r,
        })
    }

    pub(super) fn end(mut self) -> Result<()> {
        let end = self.count;
        self.line(&Line::End { end })?;
        Ok(self.file.flush()?)
    }
}
