use std::ops::Range;

const TAG_START: &str = "<!-- from ";
const TAG_END: &str = "-->";

/// A number in a doc, and the tag after it that names its source, as
/// `94<!-- from results.csv: arm64 / missed -->`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote<'a> {
    /// The line of the tag, from 1.
    pub line: usize,
    pub number: &'a str,
    /// The byte range of `number` in the doc.
    pub range: Range<usize>,
    pub source: &'a str,
    pub key: &'a str,
}

/// A tag that is not correct, and its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub line: usize,
    pub problem: MalformedTag,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MalformedTag {
    #[error("the tag has no `-->`")]
    Open,
    #[error("`{0}` is not `source: key`")]
    NoKey(String),
    #[error("no number comes immediately before the tag `{0}`")]
    NoNumber(String),
}

/// Each tagged number of `doc`, in order.
///
/// A fenced code block shows a tag and does not use it, so tags there are
/// left out.
pub fn quotes(doc: &str) -> impl Iterator<Item = Result<Quote<'_>, Malformed>> {
    let mut line_start = 0;
    let mut is_in_fence = false;
    doc.split_inclusive('\n').enumerate().flat_map(move |(index, line)| {
        let start = line_start;
        line_start += line.len();
        let is_fence = line.trim_start().starts_with("```");
        is_in_fence ^= is_fence;
        let searched = if is_in_fence || is_fence { "" } else { line };
        searched.match_indices(TAG_START).map(move |(at, _)| {
            Quote::read(doc, start + at, index + 1)
                .map_err(|problem| Malformed { line: index + 1, problem })
        })
    })
}

impl<'a> Quote<'a> {
    /// Read the tag that starts at `tag_start`.
    fn read(doc: &'a str, tag_start: usize, line: usize) -> Result<Self, MalformedTag> {
        let body = &doc[tag_start + TAG_START.len()..];
        let body = body[..body.find(TAG_END).ok_or(MalformedTag::Open)?].trim();
        let (source, key) =
            body.split_once(": ").ok_or_else(|| MalformedTag::NoKey(body.to_owned()))?;
        let range =
            number_before(doc, tag_start).ok_or_else(|| MalformedTag::NoNumber(body.to_owned()))?;
        Ok(Self {
            line,
            number: &doc[range.clone()],
            range,
            source: source.trim(),
            key: key.trim(),
        })
    }
}

/// The bytes of the number before `tag_start`, without the punctuation after
/// it.
fn number_before(doc: &str, tag_start: usize) -> Option<Range<usize>> {
    let before = doc[..tag_start].trim_end_matches(['.', ',']);
    let digits_start =
        before.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '%')).len();
    if !before[digits_start..].bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // A `-` after a letter or a digit joins two words or makes a range, as in
    // `10-20`.
    let is_negative = before[..digits_start]
        .strip_suffix('-')
        .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '-'));
    Some(digits_start - usize::from(is_negative)..before.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use rstest::rstest;

    #[test]
    fn each_tag_takes_the_number_before_it() {
        let doc = "Wrong:\n0.95%<!-- from truth: all / wrong% --> and \
                   45,937<!-- from starts.rs: exact -->.\n";
        let expected = [
            Quote { line: 2, number: "0.95%", range: 7..12, source: "truth", key: "all / wrong%" },
            Quote { line: 2, number: "45,937", range: 50..56, source: "starts.rs", key: "exact" },
        ];
        assert_eq!(quotes(doc).collect::<Vec<_>>(), expected.map(Ok));
    }

    #[rstest]
    #[case::negative("is -5", "-5")]
    #[case::range("10-20", "20")]
    #[case::table_cell("|5", "5")]
    #[case::first_in_the_doc("5", "5")]
    #[case::before_a_comma("is 5,", "5")]
    fn the_number_has_its_sign_and_no_punctuation(#[case] text: &str, #[case] number: &str) {
        let doc = format!("{text}<!-- from a.csv: b / c -->");
        let numbers: Vec<&str> = quotes(&doc).flatten().map(|quote| quote.number).collect();
        assert_eq!(numbers, [number]);
    }

    #[rstest]
    #[case::plain_comment("5<!-- a comment -->")]
    #[case::code_block("```markdown\n5<!-- from a.csv: b / c -->\n```\n")]
    fn other_text_has_no_tag(#[case] doc: &str) {
        assert_eq!(quotes(doc).count(), 0);
    }

    #[test]
    fn a_malformed_tag_does_not_hide_the_next_one() {
        let doc = "word<!-- from a.csv: b / c -->\n5<!-- from a.csv -->\n\
                   6<!-- from a.csv: b / c -->\n7<!-- from a.csv: b";
        let malformed = |line, problem| Err(Malformed { line, problem });
        assert_eq!(
            quotes(doc).collect::<Vec<_>>(),
            [
                malformed(1, MalformedTag::NoNumber("a.csv: b / c".to_owned())),
                malformed(2, MalformedTag::NoKey("a.csv".to_owned())),
                Ok(Quote { line: 3, number: "6", range: 52..53, source: "a.csv", key: "b / c" }),
                malformed(4, MalformedTag::Open),
            ]
        );
    }

    proptest! {
        #[test]
        fn any_text_is_read_without_a_panic(
            parts in prop::collection::vec(
                prop_oneof![
                    Just("<!-- from ".to_owned()),
                    Just("-->".to_owned()),
                    Just("```".to_owned()),
                    Just("\n".to_owned()),
                    "[0-9.,%: -]{0,6}",
                    ".{0,4}",
                ],
                0..20,
            ),
        ) {
            let doc = parts.concat();
            for quote in quotes(&doc).flatten() {
                prop_assert_eq!(&doc[quote.range], quote.number);
            }
        }
    }
}
