---
name: truthsayer
description: Check the numbers in Markdown docs against the CSV files, Rust files and `insta` snapshots they come from, with the `truthsayer` command. Use it when you write or change a measured number in a README, a book or a changelog, such as a benchmark result, a count or a percentage. Use it when a benchmark or a test changes its results, when `truthsayer check` fails, or when a project has a `truthsayer.toml`.
---

# truthsayer

`truthsayer` reads a tag after a number in a Markdown file, and compares the number
with the value that the tag names. If the command is not installed, run
`cargo install truthsayer --locked`.

## Workflow

1. If the results can be out of date, run the benchmark or the test that writes
   them. `truthsayer` reads only the files, so it cannot tell that they are old.
2. Find the numbers that differ:
   ```
   truthsayer check
   ```
3. Write the values of the sources into the docs:
   ```
   truthsayer update
   ```
4. Read the diff of the docs. `update` changes only the number, so correct the text
   around it if it is now wrong, such as "twice as fast".

Run the commands in the folder that has `truthsayer.toml`, or give the path with
`--config`.

## Set up a project

Write `truthsayer.toml` at the root. `docs` lists the files to check, and `sources`
lists the folders that hold the data:

```toml
docs = ["*.md"]
sources = ["bench/results"]
```

## Tag a number

Copy the number from its source, and do not write it from memory. For example,
`bench/results/results.csv` has these values:

```csv
build,functions,missed
arm64,18000,94
x86-64,21000,11
```

Put the tag immediately after the number, with no space between them. The second
tag gives a percentage that is calculated from two values:

```markdown
The scan misses 94<!-- from results.csv: arm64 / missed --> functions, which is
0.5%<!-- from results.csv: arm64 / missed % of results.csv: arm64 / functions -->.
```

The source is one of these:

| Source | Key | Value |
|---|---|---|
| `results.csv` | `row / column` | A cell of the CSV file |
| `starts.rs` | `missed` | The number in a Rust file that has `missed: 94` |
| `kernels` | `row / column` | A cell of a plain-text table in the `insta` snapshot `kernels__*.snap` |

Use the number of decimals and the thousands separators that the reader needs.
`truthsayer` rounds the source to the decimals in the docs.

If no file holds the number, tell the user. Do not make a data file by hand only to
have a source for the tag.

## Tag the numbers in a code block

A tag in a code block is visible to the reader and is not checked. Put a comment
before the block. Copy each line that has numbers, and replace each number with its
source:

````markdown
<!-- code from
"missed": [<<results.csv: arm64 / missed>>, <<results.csv: x86-64 / missed>>]
-->
```json
{ "missed": [94, 11] }
```
````

## Correct a problem

`update` corrects a number that differs. Correct these problems yourself:

- **Only one of the two has a `%`:** add or remove the `%` in the docs. If a column
  heading ends with `%`, each value in that column is a percentage.
- **The number rounds to zero:** write more decimals in the docs.
- **There is no value, or more than one value, for a key:** correct the key, so that
  it names one value.
- **A snapshot has a new result that nobody accepted:** ask the user to review it,
  for example with `cargo insta review`. Do not accept it only to pass the check.

Do not remove a tag or edit a source file to make the check pass.

The exit code is 0 if each tagged number is correct, 1 if a tag has a problem, and 2
if the check could not run.
