/// The reason that a source value cannot be compared with a number in the docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotQuotable {
    #[error("which is not a number")]
    NotANumber,
    #[error("and only one of the two has a `%`")]
    PercentDiffers,
    #[error("which is not zero but rounds to zero, so the docs need more decimals")]
    RoundsToZero,
}

/// Formats `actual` in the style of `quoted`.
///
/// The result has the same number of decimals as `quoted`, and it has thousands
/// separators if `quoted` has them. A half rounds away from zero.
pub fn restated(quoted: &str, actual: &str) -> Result<String, NotQuotable> {
    let value = Decimal::parse(actual).ok_or(NotQuotable::NotANumber)?;
    if quoted.ends_with('%') != actual.ends_with('%') {
        return Err(NotQuotable::PercentDiffers);
    }
    let percent = if quoted.ends_with('%') { "%" } else { "" };
    let digits = quoted.trim_end_matches('%');
    let rounded = value.rounded(decimals_of(quoted));
    if is_zero(&rounded) && !value.is_zero() {
        return Err(NotQuotable::RoundsToZero);
    }
    let sign = match value.is_negative && !value.is_zero() {
        true if quoted.starts_with(MINUS_SIGN) => "\u{2212}",
        true => "-",
        false => "",
    };
    let magnitude = if digits.contains(',') { with_separators(&rounded) } else { rounded };
    Ok(format!("{sign}{magnitude}{percent}"))
}

/// The number of digits after the decimal point of `number`.
pub fn decimals_of(number: &str) -> usize {
    let digits = number.trim_end_matches('%');
    digits.split_once('.').map_or(0, |(_, fraction)| fraction.len())
}

/// Calculates `part` as a percentage of `whole`, with `decimals` decimals.
pub fn percent_of(part: &str, whole: &str, decimals: usize) -> Result<String, NotQuotable> {
    let parse = |text| Decimal::parse(text).filter(|value| !value.is_negative);
    let part = parse(part).ok_or(NotQuotable::NotANumber)?;
    let whole = parse(whole).ok_or(NotQuotable::NotANumber)?;
    let fraction_len = part.fraction.len().max(whole.fraction.len());
    // This returns `None` if a number does not fit in a `u128`, or if `whole` is
    // zero.
    let calculate = || {
        let part = part.scaled(fraction_len)?;
        let whole = whole.scaled(fraction_len)?;
        let scale = 10_u128.checked_pow(u32::try_from(decimals).ok()?)?;
        let doubled = part.checked_mul(200)?.checked_mul(scale)?;
        let percent = doubled.checked_add(whole)?.checked_div(whole.checked_mul(2)?)?;
        let digits = format!("{percent:0>width$}", width = decimals + 1);
        let (whole, fraction) = digits.split_at(digits.len() - decimals);
        Some(if decimals == 0 { format!("{whole}%") } else { format!("{whole}.{fraction}%") })
    };
    let percent = calculate().ok_or(NotQuotable::NotANumber)?;
    if is_zero(percent.trim_end_matches('%')) && !part.is_zero() {
        return Err(NotQuotable::RoundsToZero);
    }
    Ok(percent)
}

fn is_zero(digits: &str) -> bool {
    digits.bytes().all(|byte| matches!(byte, b'0' | b'.'))
}

/// The Unicode minus sign, which some docs use in place of `-`.
pub const MINUS_SIGN: char = '\u{2212}';

/// Whether `text` is a decimal number, which can end with `%`.
pub fn is_number(text: &str) -> bool {
    Decimal::parse(text).is_some()
}

/// A decimal number, kept as text because a float can lose digits of a long number.
struct Decimal<'a> {
    is_negative: bool,
    whole: &'a str,
    fraction: &'a str,
}

impl<'a> Decimal<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let text = text.strip_suffix('%').unwrap_or(text);
        let (is_negative, magnitude) = match text.strip_prefix('-') {
            Some(magnitude) => (true, magnitude),
            None => (false, text),
        };
        let (whole, fraction) = match magnitude.split_once('.') {
            Some((_, "")) => return None,
            Some(parts) => parts,
            None => (magnitude, ""),
        };
        let is_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        (!whole.is_empty() && is_digits(whole) && is_digits(fraction)).then_some(Self {
            is_negative,
            whole,
            fraction,
        })
    }

    fn is_zero(&self) -> bool {
        is_zero(self.whole) && is_zero(self.fraction)
    }

    /// The number without its sign, multiplied by ten to the power of
    /// `fraction_len`. `fraction_len` must be at least the length of `fraction`.
    fn scaled(&self, fraction_len: usize) -> Option<u128> {
        format!("{}{:0<fraction_len$}", self.whole, self.fraction).parse().ok()
    }

    /// The number without its sign, rounded to `decimals` decimals.
    fn rounded(&self, decimals: usize) -> String {
        let whole = self.whole.trim_start_matches('0');
        let kept = &self.fraction[..decimals.min(self.fraction.len())];
        let mut digits = format!("0{whole}{kept:0<decimals$}").into_bytes();
        if self.fraction.as_bytes().get(decimals).is_some_and(|digit| *digit >= b'5') {
            for digit in digits.iter_mut().rev() {
                if *digit != b'9' {
                    *digit += 1;
                    break;
                }
                *digit = b'0';
            }
        }
        let digits = String::from_utf8(digits).expect("each byte is a digit");
        let (whole, fraction) = digits.split_at(digits.len() - decimals);
        let whole = match whole.trim_start_matches('0') {
            "" => "0",
            whole => whole,
        };
        if decimals == 0 { whole.to_owned() } else { format!("{whole}.{fraction}") }
    }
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
    #[case::rounded_down("1.3", "1.34999", "1.3")]
    #[case::half("0.13", "0.125", "0.13")]
    #[case::half_that_a_float_cannot_hold("1.00", "1.005", "1.01")]
    #[case::carry("9.9", "99.96", "100.0")]
    #[case::more_decimals_than_the_source("2.50", "2.5", "2.50")]
    #[case::leading_zeros("7", "007", "7")]
    #[case::less_than_one("0.3", "0.25", "0.3")]
    #[case::longer_than_a_float("9007199254740992", "9007199254740993", "9007199254740993")]
    #[case::separators("45,937", "1234567", "1,234,567")]
    #[case::separators_before_decimals("1,000.25", "1234.5", "1,234.50")]
    #[case::separators_of_a_short_number("45,937", "937", "937")]
    #[case::no_separators("45937", "1234567", "1234567")]
    #[case::negative("-1,000", "-2000", "-2,000")]
    #[case::minus_sign("\u{2212}5", "-6", "\u{2212}6")]
    #[case::zero("5", "-0.0", "0")]
    fn a_number_keeps_the_style_of_the_docs(
        #[case] quoted: &str,
        #[case] actual: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(restated(quoted, actual), Ok(expected.to_owned()));
    }

    #[rstest]
    fn a_value_that_is_no_number_is_an_error(
        #[values("-", "", "%", "fast", "inf", "NaN", "1e5", "0x1F", "1,234", "5 * 3", "5.", ".5")]
        actual: &str,
    ) {
        assert_eq!(restated("5", actual), Err(NotQuotable::NotANumber));
    }

    #[rstest]
    #[case::lost("7", "7%")]
    #[case::added("7%", "7")]
    fn a_percent_must_be_in_both(#[case] quoted: &str, #[case] actual: &str) {
        assert_eq!(restated(quoted, actual), Err(NotQuotable::PercentDiffers));
    }

    #[rstest]
    fn a_value_that_is_not_zero_must_not_become_zero(#[values("0.15", "-0.2")] actual: &str) {
        assert_eq!(restated("0", actual), Err(NotQuotable::RoundsToZero));
    }

    #[rstest]
    #[case::whole("35", "64", 0, Ok("55%"))]
    #[case::decimals("35", "64", 2, Ok("54.69%"))]
    #[case::half("1", "8", 0, Ok("13%"))]
    #[case::less_than_one("1", "1000", 1, Ok("0.1%"))]
    #[case::all("64", "64", 0, Ok("100%"))]
    #[case::zero("0", "64", 0, Ok("0%"))]
    #[case::fractions("0.5", "2.25", 1, Ok("22.2%"))]
    #[case::rounds_to_zero("1", "1000", 0, Err(NotQuotable::RoundsToZero))]
    #[case::of_zero("1", "0", 0, Err(NotQuotable::NotANumber))]
    #[case::dash("-", "64", 0, Err(NotQuotable::NotANumber))]
    #[case::negative("-1", "64", 0, Err(NotQuotable::NotANumber))]
    fn a_percent_is_exact(
        #[case] part: &str,
        #[case] whole: &str,
        #[case] decimals: usize,
        #[case] expected: Result<&str, NotQuotable>,
    ) {
        assert_eq!(percent_of(part, whole, decimals), expected.map(str::to_owned));
    }

    proptest! {
        #[test]
        fn whole_numbers_round_as_integers_do(thousandths in 0_u64..10_000_000) {
            let actual = format!("{}.{:03}", thousandths / 1000, thousandths % 1000);
            let whole = (thousandths + 500) / 1000;
            let tenths = (thousandths + 50) / 100;
            prop_assume!(whole > 0);
            prop_assert_eq!(restated("1", &actual), Ok(whole.to_string()));
            prop_assert_eq!(
                restated("1.0", &actual),
                Ok(format!("{}.{}", tenths / 10, tenths % 10))
            );
        }

        #[test]
        fn a_number_without_its_separators_is_the_same(actual in any::<i64>()) {
            let restated = restated("1,000", &actual.to_string());
            prop_assert_eq!(restated.map(|text| text.replace(',', "")), Ok(actual.to_string()));
        }
    }
}
