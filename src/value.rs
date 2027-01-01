use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

use crate::number::{NotQuotable, percent_of};
use crate::source::{Source, SourceError};

/// The source of a number in the docs.
///
/// This is one cell, or a percentage that is calculated from two cells, as in
/// `a.csv: zlib / found % of a.csv: zlib / builds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin<'a> {
    Cell(Cell<'a>),
    Percent { part: Cell<'a>, whole: Cell<'a> },
}

/// The location of one value in a source, as in `results.csv: arm64 / missed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell<'a> {
    pub source: &'a str,
    pub key: &'a str,
}

/// The reason that an origin gives no value.
#[derive(Debug, thiserror::Error)]
pub enum NoValue {
    #[error("{source_name}: {error}")]
    Source { source_name: String, error: SourceError },
    #[error("cannot give `{part}` as a percent of `{whole}`, {error}")]
    Percent { part: String, whole: String, error: NotQuotable },
}

impl<'a> Origin<'a> {
    /// Returns `None` if `text` does not have the correct form.
    pub fn parse(text: &'a str) -> Option<Self> {
        match text.split_once(" % of ") {
            Some((part, whole)) => {
                Some(Self::Percent { part: Cell::parse(part)?, whole: Cell::parse(whole)? })
            }
            None => Cell::parse(text).map(Self::Cell),
        }
    }

    /// Reads the value from its source. A percentage is calculated with `decimals`
    /// decimals, and a cell keeps the format of the source.
    pub fn value(&self, source_dirs: &[PathBuf], decimals: usize) -> Result<String, NoValue> {
        match self {
            Self::Cell(cell) => cell.value(source_dirs),
            Self::Percent { part, whole } => {
                let part = part.value(source_dirs)?;
                let whole = whole.value(source_dirs)?;
                percent_of(&part, &whole, decimals).map_err(|error| NoValue::Percent {
                    part,
                    whole,
                    error,
                })
            }
        }
    }
}

impl<'a> Cell<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let (source, key) = text.split_once(": ")?;
        Some(Self { source: source.trim(), key: key.trim() })
    }

    fn value(&self, source_dirs: &[PathBuf]) -> Result<String, NoValue> {
        Source::find(self.source, source_dirs)
            .and_then(|source| source.value(self.key))
            .map_err(|error| NoValue::Source { source_name: self.source.to_owned(), error })
    }
}

impl Display for Origin<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cell(cell) => write!(f, "{cell}"),
            Self::Percent { part, whole } => write!(f, "{part} % of {whole}"),
        }
    }
}

impl Display for Cell<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.source, self.key)
    }
}
