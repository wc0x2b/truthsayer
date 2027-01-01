use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

use crate::config::{Config, Error};
use crate::number::restated;
use crate::quote::{MalformedTag, Quote, quotes};
use crate::source::{Source, SourceError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Report each number that differs.
    Check,
    /// Correct each number that differs.
    Update,
}

/// The results of a run.
#[derive(Debug)]
pub struct Report {
    mode: Mode,
    /// How many tags the docs have.
    tags: usize,
    /// How many numbers the run wrote into the docs.
    updated: usize,
    /// The problems that the run did not correct.
    pub problems: Vec<Located>,
}

/// A problem, and the doc and line where it is.
#[derive(Debug)]
pub struct Located {
    doc: PathBuf,
    line: usize,
    problem: Problem,
}

#[derive(Debug, thiserror::Error)]
enum Problem {
    #[error("says {quoted}, but {source_name} has {actual} ({key})")]
    Differs { quoted: String, actual: String, source_name: String, key: String },
    #[error("{source_name} has `{actual}`, which is not a number ({key})")]
    NotANumber { actual: String, source_name: String, key: String },
    #[error("{source_name}: {error}")]
    Source { source_name: String, error: SourceError },
    #[error(transparent)]
    Malformed(MalformedTag),
}

/// Compares each tagged number in the docs with its source.
///
/// If a tag has a problem, the run records it and continues with the next tag.
pub fn run(config: &Config, mode: Mode) -> Result<Report, Error> {
    let mut report = Report { mode, tags: 0, updated: 0, problems: Vec::new() };
    for path in &config.docs {
        let doc = std::fs::read_to_string(path)
            .map_err(|source| Error::Read { path: path.clone(), source })?;
        let name = path.strip_prefix(&config.root).unwrap_or(path);
        let updated = report.add_doc(name, &doc, &config.source_dirs);
        if let Some(updated) = updated {
            std::fs::write(path, updated)
                .map_err(|source| Error::Write { path: path.clone(), source })?;
        }
    }
    if report.tags == 0 { Err(Error::NoQuotes) } else { Ok(report) }
}

impl Report {
    /// Checks the tags of `doc` and adds the results to the report. Returns the new
    /// text of `doc` if it must change.
    fn add_doc(&mut self, name: &Path, doc: &str, source_dirs: &[PathBuf]) -> Option<String> {
        let mut updated = String::new();
        let mut copied = 0;
        for quote in quotes(doc) {
            self.tags += 1;
            let (line, problem) = match quote {
                Err(malformed) => (malformed.line, Problem::Malformed(malformed.problem)),
                Ok(quote) => match correction(&quote, source_dirs) {
                    Ok(None) => continue,
                    Ok(Some(correction)) if self.mode == Mode::Update => {
                        updated.push_str(&doc[copied..quote.range.start]);
                        updated.push_str(&correction.restated);
                        copied = quote.range.end;
                        self.updated += 1;
                        continue;
                    }
                    Ok(Some(correction)) => (
                        quote.line,
                        Problem::Differs {
                            quoted: quote.number.to_owned(),
                            actual: correction.actual,
                            source_name: quote.source.to_owned(),
                            key: quote.key.to_owned(),
                        },
                    ),
                    Err(problem) => (quote.line, problem),
                },
            };
            self.problems.push(Located { doc: name.to_owned(), line, problem });
        }
        (copied > 0).then(|| updated + &doc[copied..])
    }
}

/// The correct number for a tag.
struct Correction {
    /// The number in the format of the source.
    actual: String,
    /// The number in the format of the docs.
    restated: String,
}

/// The correction that `quote` needs, or `None` if its number is correct.
fn correction(quote: &Quote<'_>, source_dirs: &[PathBuf]) -> Result<Option<Correction>, Problem> {
    let actual = Source::find(quote.source, source_dirs)
        .and_then(|source| source.value(quote.key))
        .map_err(|error| Problem::Source { source_name: quote.source.to_owned(), error })?;
    match restated(quote.number, &actual) {
        None => Err(Problem::NotANumber {
            actual,
            source_name: quote.source.to_owned(),
            key: quote.key.to_owned(),
        }),
        Some(restated) if restated == quote.number => Ok(None),
        Some(restated) => Ok(Some(Correction { actual, restated })),
    }
}

impl Display for Report {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for Located { doc, line, problem } in &self.problems {
            writeln!(f, "{}:{line}: {problem}", doc.display())?;
        }
        let Self { tags, updated, .. } = self;
        if self.mode == Mode::Update {
            writeln!(f, "Updated {updated} of {tags} tagged numbers.")?;
        }
        let problems = self.problems.len();
        if problems > 0 {
            writeln!(f, "{problems} of {tags} tagged numbers have a problem.")?;
        } else if self.mode == Mode::Check {
            writeln!(f, "{tags} tagged numbers are correct.")?;
        }
        if self.problems.iter().any(|located| matches!(located.problem, Problem::Differs { .. })) {
            writeln!(
                f,
                "To write the numbers of the sources into the docs, run `truthsayer update`."
            )?;
        }
        Ok(())
    }
}
