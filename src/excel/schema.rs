//! Named mappings to EXH columns, independent of readers and file formats.

use super::{ColumnType, Exh};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Field {
    /// Zero-based column index in EXH order.
    pub column: usize,
    /// Expected EXH type (including the bit number for a packed boolean).
    pub data_type: ColumnType,
}

/// A possibly partial map of field names to column indices and expected types.
#[derive(Debug, Default)]
pub struct Schema {
    fields: BTreeMap<String, Field>,
}

impl Schema {
    pub fn new(fields: BTreeMap<String, Field>) -> Self {
        Self { fields }
    }

    /// Check every declared field against an EXH. This checks the column layout,
    /// not the sheet name, client version, or business meaning of a column.
    pub fn bind(&self, header: &Exh) -> Result<BoundSchema<'_>, Error> {
        for (name, field) in &self.fields {
            let column =
                header
                    .columns()
                    .get(field.column)
                    .ok_or_else(|| Error::ColumnOutOfBounds {
                        name: name.clone(),
                        index: field.column,
                        count: header.columns().len(),
                    })?;
            if field.data_type != column.data_type {
                return Err(Error::TypeMismatch {
                    name: name.clone(),
                    expected: field.data_type,
                    actual: column.data_type,
                });
            }
        }
        Ok(BoundSchema { schema: self })
    }
}

/// A field map checked against an EXH. Indices must be used with rows from the
/// checked layout; an index does not carry the identity of its header.
#[derive(Debug)]
pub struct BoundSchema<'schema> {
    schema: &'schema Schema,
}

impl BoundSchema<'_> {
    /// Resolve a case-sensitive field name to its zero-based column index.
    pub fn index(&self, name: &str) -> Result<usize, Error> {
        self.schema
            .fields
            .get(name)
            .map(|field| field.column)
            .ok_or_else(|| Error::UnknownField(name.to_owned()))
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum Error {
    UnknownField(String),
    ColumnOutOfBounds {
        name: String,
        index: usize,
        count: usize,
    },
    TypeMismatch {
        name: String,
        expected: ColumnType,
        actual: ColumnType,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownField(name) => write!(f, "unknown schema field {name:?}"),
            Self::ColumnOutOfBounds { name, index, count } => {
                write!(
                    f,
                    "schema field {name:?}: column {index} outside {count} columns"
                )
            }
            Self::TypeMismatch {
                name,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "schema field {name:?}: expected {expected:?}, got {actual:?}"
                )
            }
        }
    }
}

impl std::error::Error for Error {}
