use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

use crate::config::{Config, Error};
use crate::number::{NotQuotable, decimals_of, restated};
use crate::quote::{MalformedTag, Place, Quote, Tags};
use crate::value::NoValue;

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
    /// The number of tagged numbers, including the numbers that a template names.
    tags: usize,
    /// The number of tags that were skipped because they are in code.
    in_code: usize,
    /// The number of corrections that the run made in the docs.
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
    #[error("says {quoted}, but the source has {actual} ({origin})")]
    Differs { quoted: String, actual: String, origin: String },
    #[error("says {quoted}, but the source has `{actual}`, {error} ({origin})")]
    NotQuotable { quoted: String, actual: String, origin: String, error: NotQuotable },
    #[error(transparent)]
    NoValue(#[from] NoValue),
    #[error(transparent)]
    Malformed(MalformedTag),
}

/// Compares each tagged number in the docs with its source.
///
/// If a tag has a problem, the run records it and continues with the next tag.
pub fn run(config: &Config, mode: Mode) -> Result<Report, Error> {
    let mut report = Report { mode, tags: 0, in_code: 0, updated: 0, problems: Vec::new() };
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
        let tags = Tags::read(doc);
        self.in_code += tags.in_code;
        for quote in tags.quotes {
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
                            origin: quote.origin.to_string(),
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
    let mut actual = quote.origin.value(source_dirs, decimals_of(quote.number))?;
    if quote.place == Place::Code && !quote.number.ends_with('%') {
        actual.truncate(actual.trim_end_matches('%').len());
    }
    match restated(quote.number, &actual) {
        Err(error) => Err(Problem::NotQuotable {
            quoted: quote.number.to_owned(),
            actual,
            origin: quote.origin.to_string(),
            error,
        }),
        Ok(restated) if restated == quote.number => Ok(None),
        Ok(restated) => Ok(Some(Correction { actual, restated })),
    }
}

impl Display for Report {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for Located { doc, line, problem } in &self.problems {
            writeln!(f, "{}:{line}: {problem}", doc.display())?;
        }
        let Self { tags, in_code, updated, .. } = self;
        if self.mode == Mode::Update {
            writeln!(f, "Updated {updated} of {tags} tagged numbers.")?;
        }
        let problems = self.problems.len();
        if problems > 0 {
            writeln!(f, "{problems} of {tags} tagged numbers have a problem.")?;
        } else if self.mode == Mode::Check {
            writeln!(f, "{tags} tagged numbers are correct.")?;
        }
        if *in_code > 0 {
            writeln!(f, "{in_code} tags in code are examples and were not checked.")?;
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
