use crate::Cell;
use rusqlite::types::{Value, ValueRef};
impl Cell {
    pub(super) fn sql(&self) -> Result<Value, ()> {
        Ok(match self {
            Self::Null => Value::Null,
            Self::Integer(n) => Value::Integer(*n),
            Self::Real(n) if n.is_finite() => Value::Real(*n),
            Self::Real(_) => return Err(()),
            Self::Text(s) => Value::Text(s.clone()),
            Self::Blob(s) => Value::Blob(hex::decode(s).map_err(|_| ())?),
        })
    }
    pub(super) fn from_sql(value: ValueRef<'_>) -> Result<Self, ()> {
        Ok(match value {
            ValueRef::Null => Self::Null,
            ValueRef::Integer(n) => Self::Integer(n),
            ValueRef::Real(n) if n.is_finite() => Self::Real(n),
            ValueRef::Real(_) => return Err(()),
            ValueRef::Text(s) => Self::Text(std::str::from_utf8(s).map_err(|_| ())?.into()),
            ValueRef::Blob(s) => Self::Blob(hex::encode(s)),
        })
    }
}
