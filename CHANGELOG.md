# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `truthsayer check` reports each tagged number in the docs that differs from its
  source: a CSV file, a Rust file or an `insta` snapshot.
- `truthsayer update` writes the numbers of the sources into the docs.
