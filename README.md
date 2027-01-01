# truthsayer

[<img alt="github" src="https://img.shields.io/badge/github-wc0x2b/truthsayer-8da0cb?style=for-the-badge&labelColor=555555&logo=github" height="20">](https://github.com/wc0x2b/truthsayer)
[<img alt="crates.io" src="https://img.shields.io/crates/v/truthsayer.svg?style=for-the-badge&color=fc8d62&logo=rust" height="20">](https://crates.io/crates/truthsayer)
[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/wc0x2b/truthsayer/main.yml?branch=master&style=for-the-badge" height="20">](https://github.com/wc0x2b/truthsayer/actions?query=branch%3Amaster)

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
README.md:1: says 94, but the source has 96 (results.csv: arm64 / missed)
1 of 1 tagged numbers have a problem.
To write the numbers of the sources into the docs, run `truthsayer update`.
$ truthsayer update
Updated 1 of 1 tagged numbers.
```

`truthsayer` reads the files that your tests or benchmarks wrote last, so it cannot
tell if a file is out of date. In CI, run the tests or benchmarks before the check.

## Installation

On x86-64 Linux, download the archive from
[GitHub releases](https://github.com/wc0x2b/truthsayer/releases). It holds a static
binary, which needs no other files:

```console
$ tar xf truthsayer-<tag>-x86_64-unknown-linux-musl.tar.gz
$ ./truthsayer --version
```

On any other system, build from the published source. This needs Rust 1.90 or
later:

```console
$ cargo install truthsayer --locked
```

To use the container image, mount the root of your project at `/work`:

```console
$ docker run --rm -v "$PWD:/work" ghcr.io/wc0x2b/truthsayer check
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

The check fails if a key matches no value or more than one value. It also fails if
the snapshot has a `.snap.new` file, which `insta` writes when a test result differs
from the snapshot.

To quote a percentage that is not in a source, name the two values to calculate it
from:

```markdown
<!-- from results.csv: arm64 / missed % of results.csv: arm64 / functions -->
```

## Number style

If the docs say `1.3%` and the source has `1.26%`, the check passes. The source is
rounded to the number of decimals in the docs, and a half rounds away from zero.
The docs can also use thousands separators, so `45,937` matches `45937`. `update`
keeps the decimals and separators that the docs use.

You must correct these errors yourself, because `update` does not:

- Only the docs or only the source has a `%`. If a column heading ends with `%`,
  each value in that column is a percentage.
- The source is not zero, but it rounds to zero in the docs. Write more decimals.

## Numbers in code

A tag inside a code block is visible to the reader. To check the numbers in a code
block, such as the data of a chart, put a `code from` comment before the block. Copy
the lines that have the numbers, and replace each number with its source:

````markdown
<!-- code from
"missed": [<<results.csv: arm64 / missed>>, <<results.csv: x86-64 / missed>>]
-->
```json
{ "missed": [94, 11] }
```
````

Each line of the comment must match exactly one place in the block. A number in code
can omit the `%` of its source.

`truthsayer` does not check tags that are inside code. The report gives the number of
tags that it skipped.

## Agent skill

[`skills/truthsayer`](https://github.com/wc0x2b/truthsayer/tree/master/skills/truthsayer)
tells a coding agent when and how to use `truthsayer`. It is one `SKILL.md` file in
the Agent Skills format, and the archive of each release also holds it. To install
it, copy the folder into the skills folder of your agent. For Claude Code, run this
in a clone or in the folder of the archive:

```console
$ mkdir -p ~/.claude/skills
$ cp -r skills/truthsayer ~/.claude/skills/
```

## Limits

`truthsayer` cannot find a number that has no tag, or a tag that names the wrong
value.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Each tagged number is correct, or `update` corrected it |
| 1 | A tag has a problem |
| 2 | The check could not run, for example because no doc has a tag |

## License

MIT or Apache-2.0, at your option.
