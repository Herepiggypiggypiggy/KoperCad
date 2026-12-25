//! Web addresses typed in the drawing open from the PDF.

use novo_canvas::Aabb;

use crate::DrawOp;

/// The address in `text`, when it holds one: `https://...`, `http://...` or `www....`.
fn address(text: &str) -> Option<String> {
    let word = text.split_whitespace().find(|w| {
        let w = w.trim_start_matches(['(', '<', '"']);
        ["https://", "http://", "www."]
            .iter()
            .any(|start| w.len() > start.len() && w.starts_with(start))
    })?;
    let word = word
        .trim_start_matches(['(', '<', '"'])
        .trim_end_matches([')', '>', '"', '.', ',', ';', ':']);
    // A PDF address is plain ASCII; a typed letter outside it would break the link.
    if !word.is_ascii() {
        return None;
    }
    Some(match word.strip_prefix("www.") {
        Some(_) => format!("https://{word}"),
        None => word.to_owned(),
    })
}

/// The address of every label that holds one, with the area of its text.
pub(crate) fn addresses(ops: &[DrawOp]) -> Vec<(Aabb, String)> {
    ops.iter()
        .filter_map(|op| match op {
            DrawOp::Label(label) => Some((label.bounds(), address(&label.text)?)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn an_address_is_found_in_a_line_of_text() {
        let of = |text: &str| address(text).unwrap_or_default();
        assert_eq!(of("https://example.com/a?b=1"), "https://example.com/a?b=1");
        assert_eq!(
            of("Manual: www.example.com/k1."),
            "https://www.example.com/k1"
        );
        assert_eq!(of("(see http://example.com)"), "http://example.com");
        for none in [
            "",
            "www.",
            "-K1",
            "https://",
            "awww.example",
            "https://voorbeeld.nl/é",
        ] {
            assert_eq!(address(none), None, "{none}");
        }
    }
}
