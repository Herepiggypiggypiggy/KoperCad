//! CSV field helpers: RFC 4180 quoting and the spreadsheet formula guard.

/// Quotes `text` when it holds the delimiter, a double quote, LF or CR; inner
/// quotes are doubled.
pub fn field(text: &str, delimiter: char) -> String {
    if text.contains([delimiter, '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// Whether a spreadsheet could read `text` as a formula: it starts with `=`,
/// `+`, `-`, `@`, tab or CR. Every IEC 81346 tag does (`-K1`), and Excel would
/// turn `-K1` into a cell reference.
pub fn needs_guard(text: &str) -> bool {
    text.starts_with(['=', '+', '-', '@', '\t', '\r'])
}

/// `text` neutralised against formula reading: the text formula `="-K1"` when
/// `text_formula` is set and it fits a formula literal (255 characters, 250
/// kept for safety), otherwise the apostrophe form `'-K1`. Call only when
/// [`needs_guard`] is true.
pub fn guard(text: &str, text_formula: bool) -> String {
    if text_formula && text.chars().count() <= 250 {
        format!("=\"{}\"", text.replace('"', "\"\""))
    } else {
        format!("'{text}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_quoted_only_when_needed() {
        assert_eq!(field("plain", ','), "plain");
        assert_eq!(field("a,b", ','), "\"a,b\"");
        assert_eq!(field("a,b", ';'), "a,b");
        assert_eq!(field("a;b", ';'), "\"a;b\"");
        assert_eq!(field("say \"hi\"", ','), "\"say \"\"hi\"\"\"");
        assert_eq!(field("two\nlines", ','), "\"two\nlines\"");
        assert_eq!(field("cr\rhere", ','), "\"cr\rhere\"");
        assert_eq!(field("", ','), "");
    }

    #[test]
    fn formula_starts_are_detected() {
        for t in ["=A1", "+1", "-K1", "@x", "\tx", "\rx"] {
            assert!(needs_guard(t), "{t:?}");
        }
        for t in ["K1", "", " -K1", "1-2"] {
            assert!(!needs_guard(t), "{t:?}");
        }
    }

    #[test]
    fn guard_picks_formula_or_apostrophe() {
        assert_eq!(guard("-K1", true), "=\"-K1\"");
        assert_eq!(guard("-K1", false), "'-K1");
        assert_eq!(guard("-a\"b", true), "=\"-a\"\"b\"");
        let long = format!("-{}", "x".repeat(250));
        assert_eq!(guard(&long, true), format!("'{long}"));
        let ok = format!("-{}", "x".repeat(249));
        assert!(guard(&ok, true).starts_with("=\""));
    }
}
