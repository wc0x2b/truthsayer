use std::io;
use std::path::{Path, PathBuf};

use crate::snapshot::{self, UnclearHeadings};

/// A file that holds the numbers that the docs quote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A CSV file with headings in the first line and row names in the first
    /// column.
    Csv(PathBuf),
    /// A Rust file that sets a field to a number, as in `missed: 94`.
    Rust(PathBuf),
    /// An `insta` snapshot that holds tables.
    Snapshot(PathBuf),
}

/// The reason that a source or a key gives no value.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("no folder of `sources` has the file `{0}`")]
    NoFile(String),
    #[error("more than one folder of `sources` has the file `{0}`")]
    ManyFiles(String),
    #[error("no snapshot starts with `{0}__`")]
    NoSnapshot(String),
    #[error("more than one snapshot starts with `{0}__`")]
    ManySnapshots(String),
    #[error("{} is a new result that nobody accepted, so the snapshot is old", path.display())]
    PendingSnapshot { path: PathBuf },
    #[error(transparent)]
    UnclearHeadings(#[from] UnclearHeadings),
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot read {} as CSV: {source}", path.display())]
    Csv { path: PathBuf, source: csv::Error },
    #[error("`{0}` is not `row / column`")]
    NotACell(String),
    #[error("there is no value for `{0}`")]
    NoValue(String),
    #[error("there is more than one value for `{0}`")]
    ManyValues(String),
}

impl Source {
    /// Finds the source `name` in `dirs`.
    ///
    /// The name `results.csv` or `starts.rs` is a file name. Any other name is a
    /// snapshot, so `kernels` finds `kernels__*.snap`.
    pub fn find(name: &str, dirs: &[PathBuf]) -> Result<Self, SourceError> {
        let as_source = match Path::new(name).extension().and_then(|extension| extension.to_str()) {
            Some("csv") => Self::Csv,
            Some("rs") => Self::Rust,
            _ => return find_snapshot(name, dirs),
        };
        let files = dirs.iter().map(|dir| dir.join(name)).filter(|path| path.is_file());
        only(files).map(as_source).map_err(|count| match count {
            NotOne::None => SourceError::NoFile(name.to_owned()),
            NotOne::Many => SourceError::ManyFiles(name.to_owned()),
        })
    }

    /// Finds the value that `key` names.
    ///
    /// If `key` ends with `%`, because the column heading does, the result also
    /// ends with `%`.
    pub fn value(&self, key: &str) -> Result<String, SourceError> {
        let values = match self {
            Self::Csv(path) => {
                let (row, column) = cell_of(key)?;
                csv_cells(&read(path)?, row, column)
                    .map_err(|source| SourceError::Csv { path: path.clone(), source })?
            }
            Self::Rust(path) => fields(&read(path)?, key),
            Self::Snapshot(path) => {
                let (row, column) = cell_of(key)?;
                let text = read(path)?;
                snapshot::cells(&text, row, column)?.into_iter().map(str::to_owned).collect()
            }
        };
        let value = only(values.into_iter()).map_err(|count| match count {
            NotOne::None => SourceError::NoValue(key.to_owned()),
            NotOne::Many => SourceError::ManyValues(key.to_owned()),
        })?;
        let is_percent = key.ends_with('%') && !value.ends_with('%');
        Ok(if is_percent { value + "%" } else { value })
    }
}

fn find_snapshot(name: &str, dirs: &[PathBuf]) -> Result<Source, SourceError> {
    let prefix = format!("{name}__");
    let mut found = Vec::new();
    for dir in dirs {
        let read_error = |source| SourceError::Read { path: dir.clone(), source };
        for entry in std::fs::read_dir(dir).map_err(read_error)? {
            let path = entry.map_err(read_error)?.path();
            let is_match = path.extension().is_some_and(|extension| extension == "snap")
                && path.file_name().is_some_and(|file| file.to_string_lossy().starts_with(&prefix));
            if is_match {
                found.push(path);
            }
        }
    }
    let snapshot = only(found.into_iter()).map_err(|count| match count {
        NotOne::None => SourceError::NoSnapshot(name.to_owned()),
        NotOne::Many => SourceError::ManySnapshots(name.to_owned()),
    })?;
    // `insta` writes this file when a test result differs from the snapshot.
    let pending = snapshot.with_extension("snap.new");
    if pending.exists() {
        return Err(SourceError::PendingSnapshot { path: pending });
    }
    Ok(Source::Snapshot(snapshot))
}

/// The reason that a search did not find exactly one item.
enum NotOne {
    None,
    Many,
}

fn only<Items: Iterator>(mut items: Items) -> Result<Items::Item, NotOne> {
    let first = items.next().ok_or(NotOne::None)?;
    if items.next().is_some() { Err(NotOne::Many) } else { Ok(first) }
}

fn read(path: &Path) -> Result<String, SourceError> {
    std::fs::read_to_string(path)
        .map_err(|source| SourceError::Read { path: path.to_owned(), source })
}

/// Splits a key such as `arm64 / missed` into its row and column.
fn cell_of(key: &str) -> Result<(&str, &str), SourceError> {
    let (row, column) =
        key.split_once(" / ").ok_or_else(|| SourceError::NotACell(key.to_owned()))?;
    Ok((row.trim(), column.trim()))
}

fn csv_cells(text: &str, row: &str, column: &str) -> Result<Vec<String>, csv::Error> {
    let mut reader = csv::ReaderBuilder::new().trim(csv::Trim::All).from_reader(text.as_bytes());
    let columns: Vec<usize> = reader
        .headers()?
        .iter()
        .enumerate()
        .filter(|(_, heading)| *heading == column)
        .map(|(index, _)| index)
        .collect();
    let mut found = Vec::new();
    for record in reader.records() {
        let record = record?;
        if record.get(0) == Some(row) {
            found.extend(columns.iter().filter_map(|&index| record.get(index)).map(str::to_owned));
        }
    }
    Ok(found)
}

/// Finds each number that `code` sets for the field `name`, as in `missed: 94`.
/// Line comments are ignored.
fn fields(code: &str, name: &str) -> Vec<String> {
    let pattern = format!("{name}: ");
    let code_of_line = |line| str::split_once(line, "//").map_or(line, |(code, _)| code);
    code.lines()
        .map(code_of_line)
        .flat_map(|line| {
            line.match_indices(&pattern).map(move |(at, pattern)| line.split_at(at + pattern.len()))
        })
        .filter(|(before, _)| {
            let before_name = &before[..before.len() - pattern.len()];
            !before_name.ends_with(|c: char| c.is_alphanumeric() || c == '_')
        })
        .map(|(_, after)| after.split([',', ';', '}', ')']).next().unwrap_or(after).trim())
        .filter(|value| value.trim_start_matches('-').starts_with(|c: char| c.is_ascii_digit()))
        .map(|value| value.replace('_', ""))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::rstest;
    use tempfile::TempDir;

    fn folder(files: &[(&str, &str)]) -> TempDir {
        let dir = tempfile::tempdir().expect("a temporary folder");
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).expect("the file is written");
        }
        dir
    }

    fn value(files: &[(&str, &str)], name: &str, key: &str) -> Result<String, String> {
        let dir = folder(files);
        Source::find(name, &[dir.path().to_owned()])
            .and_then(|source| source.value(key))
            .map_err(|error| error.to_string())
    }

    #[rstest]
    #[case::cell("arm64 / missed", Ok("94"))]
    #[case::quoted_name("x86, 64-bit / missed", Ok("11"))]
    #[case::percent_in_the_heading("arm64 / rate%", Ok("1.26%"))]
    #[case::no_row("mips / missed", Err("there is no value for `mips / missed`"))]
    #[case::no_column("arm64 / lost", Err("there is no value for `arm64 / lost`"))]
    #[case::row_two_times("arm / missed", Err("there is more than one value for `arm / missed`"))]
    #[case::no_column_in_the_key("arm64", Err("`arm64` is not `row / column`"))]
    fn a_csv_has_rows_and_columns(#[case] key: &str, #[case] expected: Result<&str, &str>) {
        let csv = "build, found, missed, rate%\narm64, 9551, 94, 1.26\n\
                   \"x86, 64-bit\", 3624, 11, 1\narm, 1, 2, 3\narm, 3, 4, 5\n";
        assert_eq!(
            value(&[("results.csv", csv)], "results.csv", key),
            expected.map(str::to_owned).map_err(str::to_owned)
        );
    }

    #[test]
    fn a_csv_row_of_another_length_is_an_error() {
        let error = value(&[("a.csv", "name,b\nrow,1,2\n")], "a.csv", "row / b").unwrap_err();
        assert!(error.contains("as CSV"), "{error}");
    }

    #[rstest]
    #[case::number("exact", Ok("45937"))]
    #[case::type_then_number("limit", Ok("0.5"))]
    #[case::not_all_digits("sum", Ok("5 * 3"))]
    #[case::exponent("large", Ok("1e5"))]
    #[case::only_in_a_comment("gone", Err("there is no value for `gone`"))]
    #[case::not_set("missed", Err("there is no value for `missed`"))]
    #[case::set_two_times("wrong", Err("there is more than one value for `wrong`"))]
    fn a_rust_file_sets_a_number_one_time(#[case] key: &str, #[case] expected: Result<&str, &str>) {
        let code = "Recovery { inexact: 3, exact: 45_937, wrong: 1 }; Recovery { wrong: 2 };\n\
                    let exact: usize = 1; Limit { limit: 0.5 } // gone: 4\n\
                    Sum { sum: 5 * 3, large: 1e5 }";
        assert_eq!(
            value(&[("starts.rs", code)], "starts.rs", key),
            expected.map(str::to_owned).map_err(str::to_owned)
        );
    }

    #[test]
    fn a_snapshot_is_found_by_the_start_of_its_name() {
        let table = "build missed\narm64     94\n";
        let files =
            [("starts__the_counts_are_locked.snap", table), ("starts_of_go__the_counts.snap", "")];
        assert_eq!(value(&files, "starts", "arm64 / missed"), Ok("94".to_owned()));
        assert_eq!(
            value(&files, "ends", "arm64 / missed"),
            Err("no snapshot starts with `ends__`".to_owned())
        );
    }

    #[test]
    fn a_snapshot_with_a_new_result_is_an_error() {
        let table = "build missed\narm64     94\n";
        let files = [("starts__x.snap", table), ("starts__x.snap.new", table)];
        let error = value(&files, "starts", "arm64 / missed").unwrap_err();
        assert!(error.ends_with("nobody accepted, so the snapshot is old"), "{error}");
    }

    #[rstest]
    #[case::snapshot("a", &["a__x.snap", "a__y.snap"], "more than one snapshot starts with `a__`")]
    #[case::no_file("a.csv", &[], "no folder of `sources` has the file `a.csv`")]
    fn a_source_must_be_one_file(
        #[case] name: &str,
        #[case] files: &[&str],
        #[case] expected: &str,
    ) {
        let files: Vec<(&str, &str)> = files.iter().map(|file| (*file, "")).collect();
        assert_eq!(value(&files, name, "b / c"), Err(expected.to_owned()));
    }

    #[test]
    fn a_file_in_two_folders_is_an_error() {
        let [first, second] = [(); 2].map(|()| folder(&[("a.csv", "")]));
        let error = Source::find("a.csv", &[first.path().to_owned(), second.path().to_owned()]);
        assert!(matches!(error, Err(SourceError::ManyFiles(_))), "{error:?}");
    }
}
