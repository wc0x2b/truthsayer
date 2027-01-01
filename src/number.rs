/// `actual`, written as the docs write `quoted`: with the same number of
/// decimals, and with its `%` and its thousands separators if it has them.
///
/// Returns `None` if `actual` is not a number.
pub fn restated(quoted: &str, actual: &str) -> Option<String> {
    let actual = parse(actual)?;
    let (digits, percent) = match quoted.strip_suffix('%') {
        Some(digits) => (digits, "%"),
        None => (quoted, ""),
    };
    let decimals = digits.split_once('.').map_or(0, |(_, fraction)| fraction.len());

    let rounded = format!("{:.decimals$}", actual.abs());
    let is_zero = rounded.bytes().all(|byte| matches!(byte, b'0' | b'.'));
    let sign = if actual < 0.0 && !is_zero { "-" } else { "" };
    let magnitude = if digits.contains(',') { with_separators(&rounded) } else { rounded };
    Some(format!("{sign}{magnitude}{percent}"))
}

/// The value of `text`, which can end with `%`.
pub fn parse(text: &str) -> Option<f64> {
    let digits = text.strip_suffix('%').unwrap_or(text);
    digits.parse().ok().filter(|value: &f64| value.is_finite())
}

/// Adds thousands separators to `number`, so `45937.5` becomes `45,937.5`.
fn with_separators(number: &str) -> String {
    let whole_len = number.find('.').unwrap_or(number.len());
    let mut separated = String::with_capacity(number.len() + whole_len / 3);
    for (index, digit) in number.char_indices() {
        if index > 0 && index < whole_len && (whole_len - index).is_multiple_of(3) {
            separated.push(',');
        }
        separated.push(digit);
    }
    separated
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use rstest::rstest;

    #[rstest]
    #[case::same("94", "94", "94")]
    #[case::rounded_to_a_whole("7%", "6.98%", "7%")]
    #[case::rounded_to_a_decimal("1.4%", "1.39%", "1.4%")]
    #[case::more_decimals_than_the_source("2.50", "2.5", "2.50")]
    #[case::percent_only_in_the_docs("12%", "12", "12%")]
    #[case::percent_only_in_the_source("12", "12%", "12")]
    #[case::separators("45,937", "1234567", "1,234,567")]
    #[case::separators_before_decimals("1,000.25", "1234.5", "1,234.50")]
    #[case::separators_of_a_short_number("45,937", "937", "937")]
    #[case::no_separators("45937", "1234567", "1234567")]
    #[case::negative("-1,000", "-2000", "-2,000")]
    #[case::negative_that_rounds_to_zero("5", "-0.2", "0")]
    fn a_number_keeps_the_style_of_the_docs(
        #[case] quoted: &str,
        #[case] actual: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(restated(quoted, actual), Some(expected.to_owned()));
    }

    #[rstest]
    fn a_source_with_no_number_gives_none(
        #[values("-", "", "%", "fast", "inf", "NaN")] actual: &str,
    ) {
        assert_eq!(restated("5", actual), None);
    }

    proptest! {
        #[test]
        fn a_restated_number_agrees_with_its_source(
            quoted in r"-?[0-9]{1,3}(,[0-9]{3}){0,2}(\.[0-9]{1,4})?%?",
            actual in -1e9..1e9_f64,
        ) {
            let actual = actual.to_string();
            let once = restated(&quoted, &actual).expect("the source is a number");
            let has_separators = once.contains(',') || !quoted.contains(',');
            prop_assume!(has_separators);
            prop_assert_eq!(restated(&once, &actual), Some(once));
        }
    }
}
