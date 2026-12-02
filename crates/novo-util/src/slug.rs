//! Slugs: a name reduced to lower-case letters and digits joined by one
//! separator character.

/// The shared core. Characters for which `keep` is true are kept (lower-cased);
/// every run of other characters becomes one `sep`. No leading or trailing
/// separator, and the result is empty when nothing was kept.
pub fn slug_with(text: &str, sep: char, keep: impl Fn(char) -> bool) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if keep(c) {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with(sep) {
            out.push(sep);
        }
    }
    while out.ends_with(sep) {
        out.pop();
    }
    out
}

/// [`slug_with`] keeping only ASCII letters and digits, so `Export 480 V`
/// with `_` becomes `export_480_v`. Non-ASCII letters count as separators.
pub fn slug_ascii(text: &str, sep: char) -> String {
    slug_with(text, sep, |c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_slug_joins_runs_with_one_separator() {
        assert_eq!(slug_ascii("Export 480 V", '_'), "export_480_v");
        assert_eq!(
            slug_ascii("  EV  charger -- 22 kW ", '-'),
            "ev-charger-22-kw"
        );
        assert_eq!(slug_ascii("", '-'), "");
        assert_eq!(slug_ascii("---", '-'), "");
    }

    #[test]
    fn ascii_slug_treats_non_ascii_as_separator() {
        assert_eq!(slug_ascii("Café Ünder", '-'), "caf-nder");
        // Kelvin sign U+212A lower-cases to ASCII `k` only when the text is
        // lower-cased first; per character it is not ASCII alphanumeric.
        assert_eq!(slug_ascii("\u{212a}ilo", '-'), "ilo");
        assert_eq!(slug_ascii(&"\u{212a}ilo".to_lowercase(), '-'), "kilo");
    }

    #[test]
    fn unicode_slug_keeps_letters_of_any_script() {
        assert_eq!(
            slug_with("Schaltplan Übersicht 2", '-', char::is_alphanumeric),
            "schaltplan-übersicht-2"
        );
        assert_eq!(
            slug_with("# Hello, World!", '-', char::is_alphanumeric),
            "hello-world"
        );
    }
}
