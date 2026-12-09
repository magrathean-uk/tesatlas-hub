// SPDX-License-Identifier: AGPL-3.0-only

//! Typed physical values, the 1.4 changed-set pack schema and the row digest.

use std::{collections::BTreeMap, sync::OnceLock};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::store::LiveStoreError;
use crate::hub_pack::PHYSICAL_TABLES_2_2;

/// The 1.4 changed-set pack schema; a live pack is a 1.4 pack.
pub(crate) const DELTA_SQL: &str = include_str!("../../import/source_db/physical_delta_pack_v1.sql");

/// One SQLite value of a physical row. REAL never occurs: the physical schema
/// keeps floating point as eight big-endian bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v")]
pub(crate) enum LiveValue {
    Null,
    Int(i64),
    Text(String),
    Blob(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColumnKind {
    Integer,
    Text,
    Blob,
}

#[derive(Debug, Clone)]
pub(crate) struct ColumnInfo {
    pub name: String,
    pub not_null: bool,
    pub kind: ColumnKind,
}

#[derive(Debug, Clone)]
pub(crate) struct TableSchema {
    pub columns: Vec<ColumnInfo>,
}

static SCHEMA: OnceLock<BTreeMap<&'static str, TableSchema>> = OnceLock::new();

/// Column names, order and nullability of one physical table, read from the
/// pack schema itself so a converter can never drift from it.
pub(crate) fn table_schema(table: &str) -> Option<&'static TableSchema> {
    SCHEMA
        .get_or_init(|| {
            let connection = Connection::open_in_memory().expect("in-memory SQLite opens");
            connection.execute_batch(DELTA_SQL).expect("the 1.4 pack schema is valid");
            let mut tables = BTreeMap::new();
            for table in PHYSICAL_TABLES_2_2 {
                let mut statement = connection
                    .prepare(&format!("PRAGMA table_info({table})"))
                    .expect("table_info prepares");
                let columns = statement
                    .query_map([], |row| {
                        let kind: String = row.get(2)?;
                        Ok(ColumnInfo {
                            name: row.get(1)?,
                            not_null: row.get::<_, i64>(3)? != 0,
                            kind: match kind.as_str() {
                                "INTEGER" => ColumnKind::Integer,
                                "TEXT" => ColumnKind::Text,
                                _ => ColumnKind::Blob,
                            },
                        })
                    })
                    .expect("table_info reads")
                    .collect::<Result<Vec<_>, _>>()
                    .expect("table_info rows");
                tables.insert(table, TableSchema { columns });
            }
            tables
        })
        .get(table)
}

pub(crate) fn static_table(table: &str) -> Option<&'static str> {
    PHYSICAL_TABLES_2_2.iter().copied().find(|name| *name == table)
}

/// The `'static` name of a column, so a builder can key cells by it.
fn static_column(table: &str, column: &str) -> Option<&'static str> {
    static NAMES: OnceLock<BTreeMap<(&'static str, String), &'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let mut names = BTreeMap::new();
            for table in PHYSICAL_TABLES_2_2 {
                for column in &table_schema(table).expect("schema").columns {
                    let leaked: &'static str = Box::leak(column.name.clone().into_boxed_str());
                    names.insert((table, column.name.clone()), leaked);
                }
            }
            names
        })
        .get(&(static_table(table)?, column.to_owned()))
        .copied()
}

/// One physical row: every column of the table in schema order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LiveRow {
    pub table: &'static str,
    pub id: i64,
    pub values: Vec<LiveValue>,
}

impl LiveRow {
    pub(crate) fn column(&self, name: &str) -> Option<&LiveValue> {
        let schema = table_schema(self.table)?;
        let index = schema.columns.iter().position(|column| column.name == name)?;
        self.values.get(index)
    }

    pub(crate) fn int(&self, name: &str) -> Option<i64> {
        match self.column(name)? {
            LiveValue::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        match self.column(name)? {
            LiveValue::Text(value) => Some(value),
            _ => None,
        }
    }

    /// The digest the pack readers compute for the same row, so a row held
    /// here and the same row read back from a pack compare equal.
    pub(crate) fn digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"teslatlas-physical-v3-typed-row/v1\0"); // rename:keep - frozen Hub format
        hash.update((self.table.len() as u16).to_be_bytes());
        hash.update(self.table.as_bytes());
        hash.update((self.values.len() as u16).to_be_bytes());
        for value in &self.values {
            match value {
                LiveValue::Null => hash.update([0]),
                LiveValue::Int(value) => {
                    hash.update([1]);
                    hash.update(value.to_be_bytes());
                }
                LiveValue::Text(value) => {
                    hash.update([2]);
                    hash.update((value.len() as u64).to_be_bytes());
                    hash.update(value.as_bytes());
                }
                LiveValue::Blob(value) => {
                    hash.update([3]);
                    hash.update((value.len() as u64).to_be_bytes());
                    hash.update(value);
                }
            }
        }
        hash.finalize().into()
    }

    pub(crate) fn encode(&self) -> Result<Vec<u8>, LiveStoreError> {
        serde_json::to_vec(&self.values).map_err(LiveStoreError::Json)
    }

    pub(crate) fn decode(table: &'static str, id: i64, blob: &[u8]) -> Result<Self, LiveStoreError> {
        let values: Vec<LiveValue> = serde_json::from_slice(blob).map_err(LiveStoreError::Json)?;
        let schema = table_schema(table).ok_or(LiveStoreError::Value("unknown physical table"))?;
        if values.len() != schema.columns.len() {
            return Err(LiveStoreError::Value("stored row does not match the pack schema"));
        }
        Ok(Self { table, id, values })
    }
}

/// Builds one row by column name; everything unset is NULL (and `_is_nan`
/// flags are 0), and a NOT NULL column left unset is refused at `finish`.
pub(crate) struct RowBuilder {
    table: &'static str,
    id: i64,
    cells: BTreeMap<&'static str, LiveValue>,
}

const I16: std::ops::RangeInclusive<i64> = -32_768..=32_767;
const I32: std::ops::RangeInclusive<i64> = -2_147_483_648..=2_147_483_647;

impl RowBuilder {
    pub(crate) fn new(table: &'static str, id: i64) -> Self {
        let mut cells = BTreeMap::new();
        cells.insert("id", LiveValue::Int(id));
        Self { table, id, cells }
    }

    /// Starts from an existing row so an edit keeps every column it does not
    /// name (a car edit keeps the source's own identifiers and timestamps).
    pub(crate) fn from_existing(row: &LiveRow) -> Result<Self, LiveStoreError> {
        let schema = table_schema(row.table).ok_or(LiveStoreError::Value("unknown physical table"))?;
        let mut builder = Self::new(row.table, row.id);
        for (column, value) in schema.columns.iter().zip(&row.values) {
            let name = static_column(row.table, &column.name)
                .ok_or(LiveStoreError::Value("unknown physical column"))?;
            builder.cells.insert(name, value.clone());
        }
        Ok(builder)
    }

    pub(crate) fn int(&mut self, column: &'static str, value: Option<i64>) -> &mut Self {
        self.cells.insert(column, value.map_or(LiveValue::Null, LiveValue::Int));
        self
    }

    /// An integer that the source stores as smallint.
    pub(crate) fn small(&mut self, column: &'static str, value: Option<i64>) -> Result<&mut Self, LiveStoreError> {
        if value.is_some_and(|value| !I16.contains(&value)) {
            return Err(LiveStoreError::Value("a smallint value is out of range"));
        }
        Ok(self.int(column, value))
    }

    pub(crate) fn int32(&mut self, column: &'static str, value: Option<i64>) -> Result<&mut Self, LiveStoreError> {
        if value.is_some_and(|value| !I32.contains(&value)) {
            return Err(LiveStoreError::Value("an integer value is out of range"));
        }
        Ok(self.int(column, value))
    }

    pub(crate) fn text(&mut self, column: &'static str, value: Option<&str>) -> &mut Self {
        self.cells
            .insert(column, value.map_or(LiveValue::Null, |value| LiveValue::Text(value.to_owned())));
        self
    }

    pub(crate) fn boolean(&mut self, column: &'static str, value: Option<bool>) -> &mut Self {
        self.int(column, value.map(i64::from))
    }

    pub(crate) fn cells_blob(&mut self, column: &'static str, bytes: Vec<u8>) -> &mut Self {
        self.cells.insert(column, LiveValue::Blob(bytes));
        self
    }

    /// Exact bits of a double precision value, big endian.
    pub(crate) fn float_bits(&mut self, column: &'static str, value: Option<f64>) -> &mut Self {
        self.cells.insert(
            column,
            value.map_or(LiveValue::Null, |value| LiveValue::Blob(value.to_bits().to_be_bytes().to_vec())),
        );
        self
    }

    /// A constrained numeric scaled to an integer (`scale` is 10, 100, 10^4
    /// or 10^6) with its tagged NaN flag.
    pub(crate) fn fixed(
        &mut self,
        column: &'static str,
        nan_column: &'static str,
        value: Option<f64>,
        scale: f64,
    ) -> Result<&mut Self, LiveStoreError> {
        match value {
            None => {
                self.cells.insert(column, LiveValue::Null);
                self.cells.insert(nan_column, LiveValue::Int(0));
            }
            Some(value) if value.is_nan() => {
                self.cells.insert(column, LiveValue::Null);
                self.cells.insert(nan_column, LiveValue::Int(1));
            }
            Some(value) => {
                let scaled = (value * scale).round();
                if !scaled.is_finite() || scaled.abs() >= 9.0e15 {
                    return Err(LiveStoreError::Value("a numeric value is out of range"));
                }
                self.cells.insert(column, LiveValue::Int(scaled as i64));
                self.cells.insert(nan_column, LiveValue::Int(0));
            }
        }
        Ok(self)
    }

    pub(crate) fn finish(self) -> Result<LiveRow, LiveStoreError> {
        let schema = table_schema(self.table).ok_or(LiveStoreError::Value("unknown physical table"))?;
        let mut cells = self.cells;
        let mut values = Vec::with_capacity(schema.columns.len());
        for column in &schema.columns {
            let value = cells.remove(column.name.as_str()).unwrap_or_else(|| {
                if column.name.ends_with("_is_nan") {
                    LiveValue::Int(0)
                } else {
                    LiveValue::Null
                }
            });
            if column.not_null && value == LiveValue::Null {
                return Err(LiveStoreError::Value("a required physical column has no value"));
            }
            let kind_ok = match (&value, column.kind) {
                (LiveValue::Null, _) => true,
                (LiveValue::Int(_), ColumnKind::Integer) => true,
                (LiveValue::Text(_), ColumnKind::Text) => true,
                (LiveValue::Blob(bytes), ColumnKind::Blob) => bytes.len() == 8,
                _ => false,
            };
            if !kind_ok {
                return Err(LiveStoreError::Value("a physical value has the wrong type"));
            }
            values.push(value);
        }
        if !cells.is_empty() {
            return Err(LiveStoreError::Value("a value names a column the table does not have"));
        }
        Ok(LiveRow { table: self.table, id: self.id, values })
    }
}

/// PostgreSQL binary timestamp microseconds (2000-01-01 epoch) of a Unix
/// millisecond instant.
pub(crate) fn pg_us(unix_ms: i64) -> Result<i64, LiveStoreError> {
    unix_ms
        .checked_mul(1_000)
        .and_then(|us| us.checked_sub(946_684_800_000_000))
        .ok_or(LiveStoreError::Value("a timestamp is out of range"))
}
