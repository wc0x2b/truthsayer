use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

use crate::number::MINUS_SIGN;
use crate::template::{Template, TemplateError};
use crate::value::Origin;

const COMMENT_START: &str = "<!--";
const COMMENT_END: &str = "-->";
const TAG_START: &str = "<!-- from ";
const CODE_TAG_START: &str = "<!-- code from\n";

/// A number in a doc, and its source.
///
/// The source comes from the tag after the number, as in
/// `94<!-- from results.csv: arm64 / missed -->`, or from a [`Template`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote<'a> {
    /// The line of the tag, or of the number if it is in code. The first line is 1.
    pub line: usize,
    pub number: &'a str,
    /// The byte range of `number` in the doc.
    pub range: Range<usize>,
    pub origin: Origin<'a>,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Text,
    /// A number in code can omit the `%` of its source, because a chart often
    /// gives the unit in a different place.
    Code,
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
    #[error(
        "`<!-- {0}` looks like a tag, but it does not start with `<!-- from ` or with a line `<!-- code from`"
    )]
    Start(String),
    #[error("`{0}` is not `source: key`")]
    NoKey(String),
    #[error("no number comes immediately before the tag `{0}`")]
    NoNumber(String),
    #[error("the code block that holds this tag has no end, so the tag is not read")]
    InOpenCodeBlock,
    #[error("no code block comes immediately after `<!-- code from`")]
    NoCodeBlock,
    #[error("`{line}` {error}")]
    Template { line: String, error: TemplateError },
    #[error("two lines of `<!-- code from` match the same number")]
    Overlap,
}

/// The tags of a doc.
#[derive(Debug, PartialEq, Eq)]
pub struct Tags<'a> {
    /// Each tag outside code, in order.
    pub quotes: Vec<Result<Quote<'a>, Malformed>>,
    /// The number of tags in code. These are examples, so they are not in `quotes`.
    pub in_code: usize,
}

impl<'a> Tags<'a> {
    pub fn read(doc: &'a str) -> Self {
        let code = code_of(doc);
        let mut tags = Self { quotes: Vec::new(), in_code: 0 };
        let mut line = 1;
        let mut counted = 0;
        for (start, _) in doc.match_indices(COMMENT_START) {
            line += doc[counted..start].matches('\n').count();
            counted = start;
            let malformed = |problem| Malformed { line, problem };
            if doc[start..].starts_with(CODE_TAG_START)
                && !code.iter().any(|code| code.range.contains(&start))
            {
                match quotes_in_code(doc, start, &code) {
                    Ok(quotes) => tags.quotes.extend(quotes.into_iter().map(Ok)),
                    Err(problem) => tags.quotes.push(Err(malformed(problem))),
                }
                continue;
            }
            let around = code.iter().find(|code| code.range.contains(&start));
            match (around, Quote::read(doc, start, line)) {
                (_, None) => {}
                (None, Some(quote)) => tags.quotes.push(quote.map_err(malformed)),
                (Some(Code { is_closed: true, .. }), Some(_)) => tags.in_code += 1,
                (Some(Code { is_closed: false, .. }), Some(_)) => {
                    tags.quotes.push(Err(malformed(MalformedTag::InOpenCodeBlock)));
                }
            }
        }
        tags
    }
}

/// Finds the numbers in a code block that the `<!-- code from` comment before it
/// gives a source for. The comment starts at `start`.
fn quotes_in_code<'a>(
    doc: &'a str,
    start: usize,
    code: &[Code],
) -> Result<Vec<Quote<'a>>, MalformedTag> {
    let body_start = start + CODE_TAG_START.len();
    let body_len = doc[body_start..].find(COMMENT_END).ok_or(MalformedTag::Open)?;
    let after = body_start + body_len + COMMENT_END.len();
    let block = code
        .iter()
        .find(|code| code.range.start >= after)
        .filter(|code| code.is_block && doc[after..code.range.start].trim().is_empty())
        .ok_or(MalformedTag::NoCodeBlock)?;
    if !block.is_closed {
        return Err(MalformedTag::InOpenCodeBlock);
    }

    let mut quotes = Vec::new();
    let templates = doc[body_start..body_start + body_len].lines().map(str::trim);
    for line in templates.filter(|line| !line.is_empty()) {
        let found = Template::parse(line)
            .and_then(|template| template.find(&doc[block.range.clone()]))
            .map_err(|error| MalformedTag::Template { line: line.to_owned(), error })?;
        quotes.extend(found.into_iter().map(|(origin, in_block)| {
            let range = block.range.start + in_block.start..block.range.start + in_block.end;
            Quote {
                line: doc[..range.start].matches('\n').count() + 1,
                number: &doc[range.clone()],
                range,
                origin,
                place: Place::Code,
            }
        }));
    }
    quotes.sort_by_key(|quote| quote.range.start);
    if quotes.is_empty() {
        return Err(MalformedTag::Template { line: String::new(), error: TemplateError::Syntax });
    }
    if quotes.windows(2).any(|pair| pair[1].range.start < pair[0].range.end) {
        return Err(MalformedTag::Overlap);
    }
    Ok(quotes)
}

/// A code block or inline code in a doc.
struct Code {
    range: Range<usize>,
    /// Whether this is a fenced code block.
    is_block: bool,
    /// False if this is a fenced code block that has no closing fence. Markdown
    /// then reads the text after the opening fence as code.
    is_closed: bool,
}

/// Finds the fenced code blocks, indented code blocks and inline code in `doc`.
fn code_of(doc: &str) -> Vec<Code> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;
    Parser::new_ext(doc, options)
        .into_offset_iter()
        .filter_map(|(event, range)| {
            let (is_block, is_closed) = match event {
                Event::Code(_) | Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) => {
                    (false, true)
                }
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                    (true, has_closing_fence(&doc[range.clone()]))
                }
                _ => return None,
            };
            Some(Code { range, is_block, is_closed })
        })
        .collect()
}

/// Whether the last line of the fenced code block `block` is a closing fence.
fn has_closing_fence(block: &str) -> bool {
    let fence_char = if block.starts_with('~') { '~' } else { '`' };
    let fence_len = block.len() - block.trim_start_matches(fence_char).len();
    let Some((_, last_line)) = block.trim_end().rsplit_once('\n') else { return false };
    // A block in a list or a quotation has an indent or a `>` before its fence.
    let last_line = last_line.trim_start_matches([' ', '\t', '>']);
    last_line.len() >= fence_len && last_line.chars().all(|c| c == fence_char)
}

impl<'a> Quote<'a> {
    /// Reads the comment that starts at `start`.
    ///
    /// Returns `None` for an ordinary comment, and an error for a comment that
    /// looks like a tag but is not correct.
    fn read(doc: &'a str, start: usize, line: usize) -> Option<Result<Self, MalformedTag>> {
        let after_start = &doc[start + COMMENT_START.len()..];
        let body = after_start.find(COMMENT_END).map(|end| &after_start[..end]);
        if doc[start..].starts_with(TAG_START) {
            return Some(match body {
                Some(body) => Self::read_tag(doc, start, line, &body[" from ".len()..]),
                None => Err(MalformedTag::Open),
            });
        }
        let text = body.unwrap_or(after_start);
        let mut words = text.split_whitespace();
        let first_word = words.next().unwrap_or_default();
        let is_like_a_code_tag = first_word.eq_ignore_ascii_case("code")
            && words.next().is_some_and(|word| word.eq_ignore_ascii_case("from"));
        let is_like_a_tag = first_word.eq_ignore_ascii_case("from")
            || is_like_a_code_tag
            || doc[..start].ends_with(|c: char| c.is_ascii_digit() || c == '%');
        is_like_a_tag.then(|| Err(MalformedTag::Start(one_line(text))))
    }

    fn read_tag(
        doc: &'a str,
        start: usize,
        line: usize,
        body: &'a str,
    ) -> Result<Self, MalformedTag> {
        let body = body.trim();
        let origin = Origin::parse(body).ok_or_else(|| MalformedTag::NoKey(one_line(body)))?;
        let range =
            number_before(doc, start).ok_or_else(|| MalformedTag::NoNumber(one_line(body)))?;
        Ok(Self { line, number: &doc[range.clone()], range, origin, place: Place::Text })
    }
}

/// The first words of `text` on one line, for use in an error message.
fn one_line(text: &str) -> String {
    const MAX_WORDS: usize = 8;
    text.split_whitespace().take(MAX_WORDS).collect::<Vec<_>>().join(" ")
}

/// The byte range of the number immediately before `tag_start`. The range does not
/// include a period or a comma after the number.
fn number_before(doc: &str, tag_start: usize) -> Option<Range<usize>> {
    let before = doc[..tag_start].trim_end_matches(['.', ',']);
    let digits_start =
        before.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '%')).len();
    if !before[digits_start..].bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let text = &before[..digits_start];
    if text.ends_with(MINUS_SIGN) {
        return Some(digits_start - MINUS_SIGN.len_utf8()..before.len());
    }
    // In `10-20`, the `-` shows a range. So a `-` after a letter or a digit is not
    // a minus sign.
    let is_negative = text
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
        let quote = |number, range, origin| Quote {
            line: 2,
            number,
            range,
            origin: Origin::parse(origin).expect("the origin is correct"),
            place: Place::Text,
        };
        let expected = [
            quote("0.95%", 7..12, "truth: all / wrong%"),
            quote("45,937", 50..56, "starts.rs: exact"),
        ];
        assert_eq!(Tags::read(doc), Tags { quotes: expected.map(Ok).to_vec(), in_code: 0 });
    }

    #[rstest]
    #[case::negative("is -5", "-5")]
    #[case::minus_sign("is \u{2212}5", "\u{2212}5")]
    #[case::range("10-20", "20")]
    #[case::table_cell("|5", "5")]
    #[case::first_in_the_doc("5", "5")]
    #[case::before_a_comma("is 5,", "5")]
    fn the_number_has_its_sign_and_no_punctuation(#[case] text: &str, #[case] number: &str) {
        let doc = format!("{text}<!-- from a.csv: b / c -->");
        let numbers: Vec<&str> =
            Tags::read(&doc).quotes.iter().flatten().map(|quote| quote.number).collect();
        assert_eq!(numbers, [number]);
    }

    const TEMPLATE: &str = "<!-- code from\nx: <<a.csv: b / c>>, <<a.csv: d / e>>;\n-->";

    #[test]
    fn a_code_block_has_its_sources_in_the_comment_before_it() {
        let doc = format!("# é\n{TEMPLATE}\n\n```\nx: 5, 6;\ny: 7\n```\n8<!-- from a: b / c -->");
        let found: Vec<_> = Tags::read(&doc)
            .quotes
            .iter()
            .flatten()
            .map(|quote| (quote.line, quote.number, quote.origin.to_string(), quote.place))
            .collect();
        assert_eq!(
            found,
            [
                (7, "5", "a.csv: b / c".to_owned(), Place::Code),
                (7, "6", "a.csv: d / e".to_owned(), Place::Code),
                (10, "8", "a: b / c".to_owned(), Place::Text),
            ]
        );
    }

    #[rstest]
    #[case::text_between("\ntext\n```\nx: 5, 6;\n```", MalformedTag::NoCodeBlock)]
    #[case::no_block("", MalformedTag::NoCodeBlock)]
    #[case::open_block("\n```\nx: 5, 6;\n", MalformedTag::InOpenCodeBlock)]
    fn a_comment_with_no_code_block_is_an_error(
        #[case] after: &str,
        #[case] expected: MalformedTag,
    ) {
        let doc = format!("{TEMPLATE}{after}");
        assert_eq!(Tags::read(&doc).quotes, [Err(Malformed { line: 1, problem: expected })]);
    }

    #[test]
    fn two_lines_cannot_name_the_same_number() {
        let doc = "<!-- code from\nx: <<a: b / c>>\n: <<a: d / e>>\n-->\n```\nx: 5\n```\n";
        assert_eq!(
            Tags::read(doc).quotes,
            [Err(Malformed { line: 1, problem: MalformedTag::Overlap })]
        );
    }

    const TAG: &str = "5<!-- from a.csv: b / c -->";

    #[rstest]
    #[case::ticks("```\n5<!-- from a.csv: b / c -->\n```")]
    #[case::tildes("~~~\n5<!-- from a.csv: b / c -->\n~~~")]
    #[case::ticks_in_longer_ticks("````\n```\n5<!-- from a.csv: b / c -->\n````")]
    #[case::in_a_list("- ```\n  5<!-- from a.csv: b / c -->\n  ```")]
    #[case::in_a_quotation("> ```\n> 5<!-- from a.csv: b / c -->\n> ```")]
    #[case::indent("text\n\n    5<!-- from a.csv: b / c -->")]
    #[case::in_a_line("`5<!-- from a.csv: b / c -->`")]
    fn a_tag_in_code_is_counted_and_not_read(#[case] code: &str) {
        let doc = format!("{TAG}\n\n{code}\n\n{TAG}\n");
        let tags = Tags::read(&doc);
        assert_eq!((tags.quotes.iter().flatten().count(), tags.in_code), (2, 1), "{tags:?}");
    }

    #[rstest]
    #[case::ticks_in_a_line("```x``` is code")]
    #[case::empty_block("```\n```")]
    #[case::ticks_in_html("<pre>\n```\n</pre>")]
    fn code_before_a_tag_does_not_hide_it(#[case] code: &str) {
        let doc = format!("{code}\n\n{TAG}\n");
        assert_eq!(Tags::read(&doc).quotes.iter().flatten().count(), 1);
    }

    #[test]
    fn a_tag_in_a_code_block_with_no_end_is_an_error() {
        for fence in ["```", "~~~", "````\n```"] {
            let doc = format!("{fence}\ncode\n\n{TAG}\n");
            let problems: Vec<_> = Tags::read(&doc)
                .quotes
                .into_iter()
                .filter_map(|quote| quote.err().map(|malformed| malformed.problem))
                .collect();
            assert_eq!(problems, [MalformedTag::InOpenCodeBlock], "{fence}");
        }
    }

    #[rstest]
    #[case::after_a_space("5 <!-- a comment -->")]
    #[case::other_comment("text<!-- output: --all -->")]
    fn another_comment_is_no_tag(#[case] doc: &str) {
        assert_eq!(Tags::read(doc), Tags { quotes: Vec::new(), in_code: 0 });
    }

    #[rstest]
    #[case::no_space("94<!--from a.csv: b / c -->")]
    #[case::capital("94<!-- From a.csv: b / c -->")]
    #[case::two_spaces("94<!--  from a.csv: b / c -->")]
    #[case::line_break("94<!-- from\na.csv: b / c -->")]
    #[case::after_a_space("94 <!--from a.csv: b / c -->")]
    #[case::other_word("94%<!-- form a.csv: b / c -->")]
    #[case::code_on_one_line("<!-- code from x: <<a.csv: b / c>> -->")]
    #[case::open("94<!--from a.csv: b / c")]
    fn a_comment_that_looks_like_a_tag_is_an_error(#[case] doc: &str) {
        let tags = Tags::read(doc);
        assert!(
            matches!(
                tags.quotes.as_slice(),
                [Err(Malformed { line: 1, problem: MalformedTag::Start(_) })]
            ),
            "{tags:?}"
        );
    }

    #[test]
    fn a_malformed_tag_does_not_hide_the_next_one() {
        let doc = "word<!-- from a.csv: b / c -->\n5<!-- from a.csv -->\n\
                   6<!-- from a.csv: b / c -->\n7<!-- from a.csv: b";
        let malformed = |line, problem| Err(Malformed { line, problem });
        let origin = Origin::parse("a.csv: b / c").expect("the origin is correct");
        assert_eq!(
            Tags::read(doc).quotes,
            [
                malformed(1, MalformedTag::NoNumber("a.csv: b / c".to_owned())),
                malformed(2, MalformedTag::NoKey("a.csv".to_owned())),
                Ok(Quote { line: 3, number: "6", range: 52..53, origin, place: Place::Text }),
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
                    Just("<!-- code from\n".to_owned()),
                    Just("x: <<a: b / c>>".to_owned()),
                    Just("x: 5".to_owned()),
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
            for quote in Tags::read(&doc).quotes.into_iter().flatten() {
                prop_assert_eq!(&doc[quote.range], quote.number);
            }
        }
    }
}
