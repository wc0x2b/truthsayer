use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// An error that stops the whole run.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("{} is not a correct configuration: {source}", path.display())]
    Syntax { path: PathBuf, source: toml::de::Error },
    #[error("`{pattern}` in `docs` is not a correct pattern: {source}")]
    Pattern { pattern: String, source: glob::PatternError },
    #[error("`{pattern}` in `docs` matches no file")]
    NoDocs { pattern: String },
    #[error("`{}` in `sources` is not a folder", path.display())]
    NoSourceDir { path: PathBuf },
    #[error("the docs have no tagged number, so there is nothing to check")]
    NoQuotes,
}

/// The keys of `truthsayer.toml`, with paths relative to its folder.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    docs: Vec<String>,
    sources: Vec<PathBuf>,
}

/// The docs to check and the folders that hold their sources.
#[derive(Debug)]
pub struct Config {
    /// The folder of the configuration file. The report shows the path of each
    /// doc relative to it.
    pub root: PathBuf,
    pub docs: BTreeSet<PathBuf>,
    pub source_dirs: Vec<PathBuf>,
}

impl Config {
    pub fn read(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path)
            .map_err(|source| Error::Read { path: path.to_owned(), source })?;
        let file: ConfigFile = toml::from_str(&text)
            .map_err(|source| Error::Syntax { path: path.to_owned(), source })?;
        let root = path.parent().unwrap_or(Path::new("")).to_owned();

        let mut docs = BTreeSet::new();
        for pattern in file.docs {
            let matching = docs_matching(&root, &pattern)?;
            if matching.is_empty() {
                return Err(Error::NoDocs { pattern });
            }
            docs.extend(matching);
        }
        let source_dirs: Vec<PathBuf> = file.sources.iter().map(|dir| root.join(dir)).collect();
        if let Some(path) = source_dirs.iter().find(|dir| !dir.is_dir()) {
            return Err(Error::NoSourceDir { path: path.clone() });
        }
        Ok(Self { root, docs, source_dirs })
    }
}

fn docs_matching(root: &Path, pattern: &str) -> Result<Vec<PathBuf>, Error> {
    let escaped_root = glob::Pattern::escape(&root.to_string_lossy());
    let full_pattern = Path::new(&escaped_root).join(pattern);
    let paths = glob::glob(&full_pattern.to_string_lossy())
        .map_err(|source| Error::Pattern { pattern: pattern.to_owned(), source })?;
    paths
        .filter(|path| path.as_ref().map_or(true, |path| path.is_file()))
        .collect::<Result<_, _>>()
        .map_err(|error| Error::Read { path: error.path().to_owned(), source: error.into() })
}
