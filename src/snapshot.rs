//! Reads the plain-text tables of an `insta` snapshot.
//!
//! A table starts with a line of headings and ends at an empty line. Each row
//! starts with its name, which can contain spaces. The values come after the name,
//! and each one is right-aligned with its heading.

use std::ops::Range;

use crate::number;

/// Each value at `row` and `column` in the tables of `snapshot`.
pub fn cells<'a>(snapshot: &'a str, row: &str, column: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut heading: Option<&str> = None;
    for line in snapshot.lines() {
        if line.trim().is_empty() || line.starts_with("---") {
            heading = None;
            continue;
        }
        let Some(heading) = heading else {
            heading = Some(line);
            continue;
        };
        let values = values_of(line);
        let Some(first_value) = values.first() else { continue };
        if line[..first_value.start].trim() != row {
            continue;
        }
        let labels = labels_of(heading, &values);
        found.extend(
            labels
                .iter()
                .zip(&values)
                .filter(|(label, _)| *label == column)
                .map(|(_, value)| &line[value.clone()]),
        );
    }
    found
}

/// Finds the heading of each value in `values`.
///
/// A heading can have more than one word, and one that is wider than its
/// column pushes the headings after it to the right. So split the words into
/// one run for each value, in order, where the ends of the runs are closest to
/// the ends of the values.
fn labels_of(heading: &str, values: &[Range<usize>]) -> Vec<String> {
    /// The best split of some of the words over some of the values.
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    struct Split {
        distance: usize,
        /// The index of the first word in the last run.
        run_start: usize,
    }

    // The first word is the heading of the row names.
    let words: Vec<Range<usize>> =
        words_of(heading).skip(1).filter(|word| &heading[word.clone()] != "|").collect();
    if words.len() < values.len() {
        return vec![String::new(); values.len()];
    }

    // `best[v][w]` is the best split of the first `w` words among the first `v` values.
    let mut best: Vec<Vec<Option<Split>>> = vec![vec![None; words.len() + 1]; values.len() + 1];
    best[0][0] = Some(Split { distance: 0, run_start: 0 });
    for v in 1..=values.len() {
        for w in v..=words.len() {
            let distance = words[w - 1].end.abs_diff(values[v - 1].end);
            best[v][w] = (v - 1..w)
                .filter_map(|run_start| {
                    let before = best[v - 1][run_start]?;
                    Some(Split { distance: before.distance + distance, run_start })
                })
                .min();
        }
    }

    let mut labels = vec![String::new(); values.len()];
    let mut run_end = words.len();
    for v in (1..=values.len()).rev() {
        let split = best[v][run_end].expect("each value has one word or more");
        let run: Vec<&str> =
            words[split.run_start..run_end].iter().map(|word| &heading[word.clone()]).collect();
        labels[v - 1] = run.join(" ");
        run_end = split.run_start;
    }
    labels
}

/// Finds the values at the end of a row. A value is a number, or a `-` for an empty
/// cell. The result does not include a `|` that separates groups of columns.
fn values_of(line: &str) -> Vec<Range<usize>> {
    let words: Vec<Range<usize>> = words_of(line).collect();
    let is_value = |word: &Range<usize>| {
        let word = &line[word.clone()];
        matches!(word, "|" | "-") || number::parse(word).is_some()
    };
    let first_value = words.iter().rposition(|word| !is_value(word)).map_or(0, |last| last + 1);
    words[first_value..].iter().filter(|word| &line[(*word).clone()] != "|").cloned().collect()
}

/// The byte range of each word in `line`.
fn words_of(line: &str) -> impl Iterator<Item = Range<usize>> {
    line.split_whitespace().map(|word| {
        let start = word.as_ptr().addr() - line.as_ptr().addr();
        start..start + word.len()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use rstest::rstest;

    const TABLES: &str = "\
---
source: tests/truth.rs
expression: out
---
library                cases  right homo wrong  gone   new | in lib found inline ranks top1 top5
zlib1g arm64               1    118    0     0     0     0 |     1     1      0     1    1    1
all                      218 264955    0   129   240   313 |   193   193     52   365  163  187

kernel                                 right renamed unproven  twin homonym  wrong  wrong% at most
arm-ex6100v2 22.03.2/22.03.5           23009      10        2     7       0     23   0.10%   0.11%

releases                               right renamed unproven  twin homonym  wrong  wrong% at most
all                                   243104     960      518   698      64   2278   0.95%   1.15%

build      rank:a rank:b
zlib-O2         -      3
";

    #[rstest]
    #[case::name_with_a_space("zlib1g arm64", "right", &["118"])]
    #[case::heading_of_two_words("all", "in lib", &["193"])]
    #[case::heading_out_of_line("all", "top1", &["163"])]
    #[case::percent("arm-ex6100v2 22.03.2/22.03.5", "at most", &["0.11%"])]
    #[case::dash("zlib-O2", "rank:a", &["-"])]
    #[case::after_a_dash("zlib-O2", "rank:b", &["3"])]
    #[case::two_tables("all", "wrong", &["129", "2278"])]
    #[case::no_row("zlib1g armhf", "right", &[])]
    #[case::no_column("all", "lost", &[])]
    fn a_cell_is_found_by_its_row_and_its_heading(
        #[case] row: &str,
        #[case] column: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(cells(TABLES, row, column), expected);
    }

    #[test]
    fn a_row_with_more_values_than_headings_has_no_cell() {
        assert_eq!(cells("name a\nrow 1 2\n", "row", "a"), [""; 0]);
    }

    proptest! {
        #[test]
        fn any_table_is_read_without_a_panic(
            table in "([a-zé|%-]{0,3}[ 0-9]{0,5}\n?){0,20}",
            column in "[a-z]",
        ) {
            cells(&table, "a", &column);
        }
    }
}
