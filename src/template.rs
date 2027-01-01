//! Reads the comment that gives the sources of the numbers in a code block.
//!
//! A tag inside a code block is visible to the reader, so the sources are in a
//! comment before the block. The comment repeats the lines that have numbers, and
//! replaces each number with its source:
//!
//! ````markdown
//! <!-- code from
//! data: <<a.csv: zlib / found>>, <<a.csv: lua / found>>;
//! -->
//! ```
//! data: 35, 94;
//! ```
//! ````

use std::ops::Range;

use crate::number::MINUS_SIGN;
use crate::value::Origin;

/// A line of a `<!-- code from` comment, with the source of each number.
#[derive(Debug, PartialEq, Eq)]
pub struct Template<'a> {
    /// The text before the first number.
    start: &'a str,
    /// Each number, and the text after it.
    numbers: Vec<(Origin<'a>, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("is not text and then `<<source: key>>`")]
    Syntax,
    #[error("matches no text of the code block")]
    NoMatch,
    #[error("matches more than one text of the code block")]
    ManyMatches,
}

impl<'a> Template<'a> {
    pub fn parse(line: &'a str) -> Result<Self, TemplateError> {
        let mut parts = line.trim().split("<<");
        let start = parts.next().unwrap_or_default();
        let numbers = parts
            .map(|part| {
                let (origin, text) = part.split_once(">>")?;
                Some((Origin::parse(origin)?, text))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(TemplateError::Syntax)?;
        if start.is_empty() || numbers.is_empty() {
            return Err(TemplateError::Syntax);
        }
        Ok(Self { start, numbers })
    }

    /// Finds the one place in `code` that matches this template, and returns the
    /// origin and the byte range of each number there.
    pub fn find(&self, code: &str) -> Result<Vec<(Origin<'a>, Range<usize>)>, TemplateError> {
        let mut matches = code
            .match_indices(self.start)
            .filter_map(|(at, start)| self.match_numbers(code, at + start.len()));
        let found = matches.next().ok_or(TemplateError::NoMatch)?;
        if matches.next().is_some() { Err(TemplateError::ManyMatches) } else { Ok(found) }
    }

    fn match_numbers(&self, code: &str, start: usize) -> Option<Vec<(Origin<'a>, Range<usize>)>> {
        let is_in_number =
            |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '%' | '-' | MINUS_SIGN);
        let mut at = start;
        let mut found = Vec::new();
        for (origin, text_after) in &self.numbers {
            let rest = &code[at..];
            let run = &rest[..rest.find(|c| !is_in_number(c)).unwrap_or(rest.len())];
            let number = run.trim_end_matches(['.', ',']);
            if !number.contains(|c: char| c.is_ascii_digit()) {
                return None;
            }
            let end = at + number.len();
            found.push((*origin, at..end));
            at = end + code[end..].strip_prefix(text_after).map(|_| text_after.len())?;
        }
        // If the code has one more number here, the template gives no source for it.
        let has_more = self.numbers.last().is_some_and(|(_, text)| text.is_empty())
            && code[at..].starts_with(is_in_number);
        (!has_more).then_some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::rstest;

    fn numbers<'a>(template: &str, code: &'a str) -> Result<Vec<&'a str>, TemplateError> {
        let found = Template::parse(template)?.find(code)?;
        Ok(found.into_iter().map(|(_, range)| &code[range]).collect())
    }

    #[rstest]
    #[case::list("b { data: <<s: a / b>>, <<s: c / d>>; }", &["4,522", "-0.5%"])]
    #[case::part_of_a_line("a { data: <<s: a / b>>,", &["1"])]
    #[case::percent("c: <<s: a / b % of s: a / c>>", &["7"])]
    fn a_template_finds_its_numbers(#[case] template: &str, #[case] expected: &[&str]) {
        let code = "```\na { data: 1, 2; }\nb { data: 4,522, -0.5%; }\nc: 7\n```";
        assert_eq!(numbers(template, code).as_deref(), Ok(expected));
    }

    #[rstest]
    #[case::other_text("z: <<s: a / b>>", TemplateError::NoMatch)]
    #[case::number_with_no_source("a: <<s: a / b>>", TemplateError::NoMatch)]
    #[case::too_many_numbers("b: <<s: a / b>>, <<s: a / b>>", TemplateError::NoMatch)]
    #[case::two_places("c: <<s: a / b>>", TemplateError::ManyMatches)]
    #[case::no_number("a: 1", TemplateError::Syntax)]
    #[case::no_text_before("<<s: a / b>>", TemplateError::Syntax)]
    #[case::no_end("a: <<s: a / b", TemplateError::Syntax)]
    #[case::no_key("a: <<s>>", TemplateError::Syntax)]
    fn a_template_must_fit_one_place(#[case] template: &str, #[case] expected: TemplateError) {
        assert_eq!(numbers(template, "a: 1, 2\nb: 3\nc: 4\nc: 5\n"), Err(expected));
    }
}
