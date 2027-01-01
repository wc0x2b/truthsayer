# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.2](https://github.com/wc0x2b/truthsayer/compare/v0.1.1...v0.1.2) - 2027-01-01

### Added

- `skills/truthsayer` is a skill in the Agent Skills format. It tells a coding agent
  when and how to use `truthsayer`. The archive of each GitHub release also holds it.
- Each release has a container image, `ghcr.io/wc0x2b/truthsayer`, which holds the
  same static binary as the release archive.

## [0.1.1](https://github.com/wc0x2b/truthsayer/compare/v0.1.0...v0.1.1) - 2027-01-01

### Added

- Each GitHub release has a static binary for x86-64 Linux.

## [0.1.0] - 2027-01-01

### Added

- `truthsayer check` reports each tagged number in the docs that differs from its
  source: a CSV file, a Rust file or an `insta` snapshot.
- `truthsayer update` replaces the numbers in the docs that differ from their sources.
- A `<!-- code from` comment names the sources of the numbers in a code block, such
  as the data of a chart.
- A tag with `a % of b` checks a percentage that is calculated from two values.
