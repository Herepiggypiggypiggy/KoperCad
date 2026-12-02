//! Part of the former single-file `cadmatch.rs`; no behaviour change.

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Arg {
    Str(String),
    List(Vec<Arg>),
    Other,
}

/// Parameter lists of every `NAME(...)` entity instance in STEP text, at
/// most [`MAX_ENTITIES`] of them. An entity instance (`#12=PRODUCT(`) must
/// follow `=`, so `PRODUCT(` is not found inside `PRODUCT_DEFINITION(`; the
/// header entities (`FILE_NAME(`) have no `#12=`.
pub(super) fn step_entities(text: &str, name: &str, instance: bool) -> Vec<Vec<Arg>> {
    const MAX_ENTITIES: usize = 64;
    let needle = format!("{name}(");
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    // Entity names are upper case in practice; a lower-case file is read as is.
    for (at, _) in text.match_indices(&needle) {
        let mut b = at;
        while b > 0 && bytes[b - 1].is_ascii_whitespace() {
            b -= 1;
        }
        if instance && (b == 0 || bytes[b - 1] != b'=') {
            continue;
        }
        let mut i = at + needle.len();
        let end = (i + 4096).min(text.len());
        let slice = &text[..floor_char_boundary(text, end)];
        out.push(parse_list(slice, &mut i));
        if out.len() >= MAX_ENTITIES {
            break;
        }
    }
    out
}

pub(super) fn floor_char_boundary(text: &str, mut i: usize) -> usize {
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Parses until the `)` that closes the list; `i` starts just after `(`.
pub(super) fn parse_list(text: &str, i: &mut usize) -> Vec<Arg> {
    let b = text.as_bytes();
    let mut args = Vec::new();
    while *i < b.len() {
        match b[*i] {
            b')' => {
                *i += 1;
                return args;
            }
            b'(' => {
                *i += 1;
                args.push(Arg::List(parse_list(text, i)));
            }
            b'\'' => {
                *i += 1;
                let mut s = Vec::new();
                while *i < b.len() {
                    if b[*i] == b'\'' {
                        if b.get(*i + 1) == Some(&b'\'') {
                            s.push(b'\'');
                            *i += 2;
                            continue;
                        }
                        *i += 1;
                        break;
                    }
                    s.push(b[*i]);
                    *i += 1;
                }
                args.push(Arg::Str(String::from_utf8_lossy(&s).into_owned()));
            }
            b',' | b' ' | b'\t' | b'\r' | b'\n' => *i += 1,
            _ => {
                // $, *, numbers, #refs, .ENUM.: one argument we do not use.
                while *i < b.len() && !matches!(b[*i], b',' | b')' | b'(' | b'\'') {
                    *i += 1;
                }
                args.push(Arg::Other);
            }
        }
    }
    args
}

// ---------------------------------------------------------------------
// Names against an article.
// ---------------------------------------------------------------------
