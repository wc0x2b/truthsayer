# truthsayer

`truthsayer` compares the numbers in your Markdown docs with the data files they
come from, and can update the docs when the data changes. Put a tag after a number
to name its source:

```markdown
The scan misses 94<!-- from results.csv: arm64 / missed --> functions.
```

The tag is an HTML comment, so the rendered page does not show it. When the number
in `results.csv` changes, the check fails:

```console
$ truthsayer check
README.md:1: says 94, but results.csv has 96 (arm64 / missed)
1 of 1 tagged numbers have a problem.
To write the numbers of the sources into the docs, run `truthsayer update`.
$ truthsayer update
Updated 1 of 1 tagged numbers.
```

`truthsayer` reads the files that your tests or benchmarks wrote last, so it cannot
tell if a file is out of date. In CI, run the tests or benchmarks before the check.

## Installation

```console
$ cargo install --path .
```

## Configuration

Put `truthsayer.toml` at the root of your project. The paths are relative to it.

```toml
docs = ["*.md", "book/src/**/*.md"]
sources = ["bench/results", "tests/snapshots"]
```

`docs` lists the files to check, and `sources` lists the folders that hold the
data. To use another file, give `--config <FILE>`.

## Sources

A tag is `<!-- from source: key -->`. The source is one of these:

| Source | Key | Value |
|---|---|---|
| `results.csv` | `row / column` | The cell in the row whose first column is `row`, under the heading `column` |
| `starts.rs` | `missed` | The number that the Rust file sets one time, as `missed: 94` |
| `kernels` | `row / column` | The cell of a plain-text table in the `insta` snapshot `kernels__*.snap` |

A key must name one value. If it names none or more than one, the check fails.

## Number style

The docs choose how to write a number, and `update` keeps that style. For
example, `1.3%` agrees with a source of `1.26%`, and `45,937` agrees with
`45937`.

Tags in a fenced code block are examples, so `truthsayer` does not read them.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Each tagged number is correct, or `update` corrected it |
| 1 | A tag has a problem |
| 2 | The check could not run, for example because no doc has a tag |

## License

MIT or Apache-2.0, at your option.
