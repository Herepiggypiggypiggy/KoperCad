//! No message a user reads carries an internal setting key or a command line
//! (lesson walk, batches 36 to 39): a project setting is named as the window
//! that sets it names it, and a property as it can be typed under
//! Edit > Properties of the selection.

use std::path::Path;

/// The string literals of a source file, with line continuations joined.
/// Comments are skipped; so is everything from the unit tests on.
fn literals(source: &str) -> Vec<(usize, String)> {
    let source = source.split("#[cfg(test)]\nmod ").next().unwrap_or(source);
    let mut out = Vec::new();
    let mut chars = source.chars().peekable();
    let mut line = 1;
    let mut previous = ' ';
    while let Some(c) = chars.next() {
        match c {
            '\n' => line += 1,
            '/' if chars.peek() == Some(&'/') => {
                while chars.peek().is_some_and(|c| *c != '\n') {
                    chars.next();
                }
            }
            // A quote character literal, not the start of a string.
            '"' if previous != '\'' => {
                let start = line;
                let mut text = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('\n') => {
                                line += 1;
                                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                                    if chars.next() == Some('\n') {
                                        line += 1;
                                    }
                                }
                            }
                            Some(escaped) => text.push(escaped),
                            None => break,
                        },
                        '\n' => {
                            line += 1;
                            text.push(c);
                        }
                        c => text.push(c),
                    }
                }
                out.push((start, text));
            }
            _ => {}
        }
        previous = c;
    }
    out
}

/// The first internal name in a sentence, if it has one.
fn internal_name(text: &str) -> Option<String> {
    // Only sentences: a literal without a space is a key the program reads.
    if !text.contains(' ') {
        return None;
    }
    if text.contains("kopercad-cli") {
        return Some("kopercad-cli".to_owned());
    }
    for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || "._{}-/`".contains(c))) {
        let ticked = word.starts_with('`');
        let word = word.trim_matches(['`', '.']);
        let dotted = ["machine.", "supply.", "plant.", "panel.", "standards."]
            .iter()
            .any(|p| word.strip_prefix(p).is_some_and(|rest| rest.len() > 1));
        if dotted || (ticked && word.contains('_')) {
            return Some(word.to_owned());
        }
    }
    None
}

fn scan(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(&path, found);
            continue;
        }
        // Readers of JSON plant files name the field of the file, which is
        // what its author has to correct.
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("calc/spec.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for (line, text) in literals(&source) {
            if let Some(name) = internal_name(&text) {
                found.push(format!("{}:{line}: {name} in \"{text}\"", path.display()));
            }
        }
    }
}

#[test]
fn no_message_names_an_internal_setting_or_a_command_line() {
    let mut found = Vec::new();
    scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_scan_finds_what_it_is_for() {
    for text in [
        "state `machine.estop_required = false`",
        "override with standards.iec60204.max_drop_pct.",
        "Emergency stop devices without a `stop_category`",
        "load it (`kopercad-cli calc --tables`)",
    ] {
        assert!(internal_name(text).is_some(), "{text}");
    }
    for text in [
        "machine.phase_sequence_risk",
        "Choose “Earthing system” in Check > Electrical inputs.",
        "add the property “stop category” (0, 1 or 2)",
    ] {
        assert!(internal_name(text).is_none(), "{text}");
    }
}
