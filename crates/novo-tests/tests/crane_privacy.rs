//! Provenance screen of the crane kit and of what the crane generator writes (lane L9).
//!
//! Nothing about a customer, a site or a person may be in the kit, in the repository files that
//! belong to the crane work, or in a generated project. Two screens run:
//!
//! 1. Shape rules that need no list and are safe to keep in the repository: e-mail addresses,
//!    telephone numbers, drive letters and user-profile paths of a PC, and share paths.
//! 2. A term list that lives ONLY on the private project mount, never in the repository. Its path
//!    is `KOPERCAD_PRIVACY_TERMS` (default `/mnt/project-files/handoff/privacy-screen/terms.txt`).
//!    One term per line; `#` starts a comment; a line `sha256:<hex>` holds the hash of a term
//!    after normalising it (lower case, letters and digits only), so even the list file can be
//!    kept unreadable. A term matches on word boundaries in the normalised text, so `ab` does not
//!    hit inside `table`. With no list the second screen is skipped and says so; set
//!    `KOPERCAD_PRIVACY_REQUIRED=1` (the nightly run does) to make a missing list a failure.
//!
//! A failure names the file and the kind of hit, never the term itself, because the test output
//! is public.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use novo_addons::kit_content::crane_answers::crane_answers;
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::{NoPicks, Wizard};
use novo_examples::crane_profile::run::run;
use serde_json::json;
use sha2::{Digest, Sha256};

#[path = "support/crane_kit.rs"]
mod crane_kit;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Text files the crane work owns: the kit, the profile data of the generator, the golden files
/// of the option matrix and the crane notes.
fn scanned_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in [
        "addons/crane-kit",
        "crates/novo-examples/src/crane_profile",
        "crates/novo-tests/tests/crane_golden",
        "crates/novo-checks/src/crane",
    ] {
        walk(&root().join(dir), &mut out);
    }
    let design = root().join("docs/design/crane-kit.md");
    if design.exists() {
        out.push(design);
    }
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for e in read.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if let Ok(bytes) = std::fs::read(&p) {
            // Binary files (STEP models, images) are screened by name only.
            if std::str::from_utf8(&bytes).is_ok() {
                out.push(p);
            }
        }
    }
}

fn normalise(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Words of a text, lower case, split on anything that is not a letter or digit.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Short names of terms that are also ordinary electrical vocabulary: a hit on one of these alone
/// is not a finding (they hold no name, so they may be committed). Screener rulings only.
const GENERIC_WORDS: [&str; 1] = ["mcb"];

struct Terms {
    /// Terms as words joined by one space (`acme works`).
    phrases: BTreeSet<String>,
    /// One-word spellings: the compact form of every term (`acmeworks`), for text that writes a
    /// name without a space.
    compact: BTreeSet<String>,
    hashed: BTreeSet<String>,
    longest: usize,
}

impl Terms {
    fn parse(text: &str) -> Self {
        let mut phrases = BTreeSet::new();
        let mut compact = BTreeSet::new();
        let mut hashed = BTreeSet::new();
        let mut longest = 1;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(h) = line.strip_prefix("sha256:") {
                hashed.insert(h.trim().to_lowercase());
                // The hash does not tell how many words the term had: look at phrases up to 4.
                longest = longest.max(4);
            } else {
                let w = words(line);
                longest = longest.max(w.len());
                let t = normalise(line);
                if t.len() >= 3 && !GENERIC_WORDS.contains(&t.as_str()) {
                    phrases.insert(w.join(" "));
                    compact.insert(t);
                }
            }
        }
        Self {
            phrases,
            compact,
            hashed,
            longest,
        }
    }

    fn is_empty(&self) -> bool {
        self.phrases.is_empty() && self.hashed.is_empty()
    }

    /// Whether a word or phrase of the text (up to `longest` words) is a term, on word
    /// boundaries: `ab` is not found in `table`, and two words are not one name.
    fn hit(&self, text: &str) -> bool {
        let w = words(text);
        for i in 0..w.len() {
            if self.compact.contains(&normalise(&w[i])) {
                return true;
            }
            let mut spaced = String::new();
            let mut joined = String::new();
            for (n, word) in w.iter().skip(i).take(self.longest).enumerate() {
                if n > 0 {
                    spaced.push(' ');
                }
                spaced.push_str(word);
                joined.push_str(&normalise(word));
                if self.phrases.contains(&spaced) {
                    return true;
                }
                if !self.hashed.is_empty()
                    && self
                        .hashed
                        .contains(&hex(&Sha256::digest(joined.as_bytes())))
                {
                    return true;
                }
            }
        }
        false
    }
}

/// Hits of the shape rules in one line: what kind of thing it looks like.
fn shapes(line: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    // An e-mail address: a word, `@`, a dotted domain. A git author noreply address is the one
    // allowed shape (the repository's own commits use it, never inside kit files).
    for (i, _) in line.match_indices('@') {
        let (before, after) = (&line[..i], &line[i + 1..]);
        let local = before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '.' || c == '_' || c == '-');
        let domain: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '.' || *c == '-')
            .collect();
        if local && domain.contains('.') && !domain.ends_with('.') && !domain.contains("noreply") {
            out.push("e-mail address");
        }
    }
    // Windows paths of a PC or a share: a drive letter, or a UNC share.
    let b = line.as_bytes();
    for i in 0..b.len().saturating_sub(2) {
        let boundary = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        if boundary && b[i].is_ascii_alphabetic() && b[i + 1] == b':' && b[i + 2] == b'\\' {
            out.push("drive path");
        }
    }
    if line.contains("\\\\") && line.split("\\\\").skip(1).any(|r| r.contains('\\')) {
        out.push("share path");
    }
    if line.contains("/Users/") || line.contains("/home/") && line.contains("/Documents") {
        out.push("user folder path");
    }
    // A telephone number: a plus sign followed by a run of digits, spaces, dashes and brackets
    // holding at least eight digits.
    for (i, _) in line.match_indices('+') {
        let run: String = line[i + 1..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || " -()".contains(*c))
            .collect();
        if run.chars().filter(char::is_ascii_digit).count() >= 8 {
            out.push("telephone number");
        }
    }
    // Name-free structural patterns: a factory drawing number (8-12345, 8-1234-1), a document id
    // (CD- and nine digits), an order or project number (6 to 8 digits near the word).
    let lower = line.to_lowercase();
    let lb = lower.as_bytes();
    let digit_run = |from: usize| lb[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    for (i, _) in lower.match_indices("8-") {
        let boundary = i == 0 || !lb[i - 1].is_ascii_alphanumeric();
        let n = digit_run(i + 2);
        let after = i + 2 + n;
        let next_ok = after >= lb.len() || !lb[after].is_ascii_alphanumeric();
        let dashed =
            lb.get(after) == Some(&b'-') && lb.get(after + 1).is_some_and(u8::is_ascii_digit);
        if boundary && (4..=5).contains(&n) && (next_ok || dashed) {
            out.push("drawing number");
        }
    }
    for (i, _) in lower.match_indices("cd-") {
        if (i == 0 || !lb[i - 1].is_ascii_alphanumeric()) && digit_run(i + 3) == 9 {
            out.push("document id");
        }
    }
    for word in ["order", "project", "folder", "ordernr"] {
        for (i, _) in lower.match_indices(word) {
            // `order_number` and `order_list` are keys of the kit's own data, not an order.
            if lb.get(i + word.len()) == Some(&b'_') {
                continue;
            }
            let start = i + word.len();
            let window = &lower[start..lower.len().min(start + 40)];
            let wb = window.as_bytes();
            let mut j = 0;
            while j < wb.len() {
                if wb[j].is_ascii_digit() {
                    let n = wb[j..].iter().take_while(|c| c.is_ascii_digit()).count();
                    let alone = (j == 0 || !wb[j - 1].is_ascii_alphanumeric())
                        && wb.get(j + n).is_none_or(|c| !c.is_ascii_alphanumeric());
                    let size = window[j + n..].starts_with(" bytes");
                    if (6..=8).contains(&n) && alone && !size {
                        out.push("order or project number");
                    }
                    j += n;
                } else {
                    j += 1;
                }
            }
        }
    }
    out
}

fn is_binary_text_exempt(path: &Path) -> bool {
    // The licence text and the Cargo lock-like files carry addresses by design.
    path.file_name()
        .is_some_and(|n| n == "LICENSE" || n == "Cargo.lock")
}

fn rel(p: &Path) -> String {
    p.strip_prefix(root())
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

fn term_list() -> Option<Terms> {
    let path = std::env::var("KOPERCAD_PRIVACY_TERMS")
        .unwrap_or_else(|_| "/mnt/project-files/handoff/privacy-screen/terms.txt".into());
    let path = PathBuf::from(path);
    // The merged list when there is one, else every `terms*.txt` beside it (the screeners'
    // own lists).
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.is_empty()
        && let Some(dir) = path.parent()
        && let Ok(read) = std::fs::read_dir(dir)
    {
        let mut files: Vec<PathBuf> = read
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("terms") && n.ends_with(".txt"))
            })
            .collect();
        files.sort();
        for f in files {
            text.push_str(&std::fs::read_to_string(f).unwrap_or_default());
            text.push('\n');
        }
    }
    let t = Terms::parse(&text);
    (!t.is_empty()).then_some(t)
}

#[test]
fn the_screen_itself_finds_what_it_should() {
    // Self-test with an invented list, so a broken matcher cannot pass silently.
    let t = Terms::parse(&format!(
        "# comment\nAcme Works\nzed\nsha256:{}\n",
        hex(&Sha256::digest(b"hiddenname"))
    ));
    assert!(t.hit("built for Acme Works in 2024"));
    assert!(t.hit("ACME-WORKS"));
    assert!(t.hit("Hidden name"));
    assert!(!t.hit("a table and a tablet"), "inside a word is no hit");
    assert!(!t.hit("zedge"), "a longer word is no hit");
    assert!(t.hit("zed"));
    assert_eq!(shapes("write to someone@example.com"), ["e-mail address"]);
    assert_eq!(shapes(r"saved in C:\Orders\x"), ["drive path"]);
    assert_eq!(shapes(r"\\server\share\file"), ["share path"]);
    assert_eq!(shapes("call +31 6 1234 5678"), ["telephone number"]);
    assert_eq!(shapes("drawing 8-12345-1 sheet"), ["drawing number"]);
    assert_eq!(shapes("see CD-123456789"), ["document id"]);
    assert_eq!(shapes("Order no. 1234567 for"), ["order or project number"]);
    assert!(shapes("order 12 pieces, 8-pole, 18-1234").is_empty());
    assert!(shapes("order_number = \"777313\"").is_empty());
    assert!(shapes("project json: 810892 bytes, fnv1a 29604c11").is_empty());
    assert!(shapes("project = \"7add3f456eccc9253009bb6\"").is_empty());
    assert!(shapes("Co 60359643+x@users.noreply.github.com").is_empty());
    assert!(shapes("a@b is not an address, 12 V and 1.5 mm2").is_empty());
    assert!(shapes("-Q1 400 V 3~ 50 Hz, page 12/3.4").is_empty());
}

#[test]
fn no_file_of_the_crane_work_has_a_personal_or_site_shape() {
    let files = scanned_files();
    assert!(files.len() > 50, "the scan reads {} files", files.len());
    let mut hits = Vec::new();
    for f in &files {
        if is_binary_text_exempt(f) {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap();
        for (n, line) in text.lines().enumerate() {
            for kind in shapes(line) {
                hits.push(format!("{}:{}: {kind}", rel(f), n + 1));
            }
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

#[test]
fn no_term_of_the_private_list_is_in_the_kit_the_goldens_or_a_generated_project() {
    let Some(terms) = term_list() else {
        assert!(
            std::env::var("KOPERCAD_PRIVACY_REQUIRED").is_err(),
            "KOPERCAD_PRIVACY_REQUIRED is set but there is no term list"
        );
        eprintln!("skipped: no private term list (KOPERCAD_PRIVACY_TERMS); the shape screen ran");
        return;
    };
    let mut hits = Vec::new();
    for f in scanned_files() {
        let text = std::fs::read_to_string(&f).unwrap();
        if terms.hit(&text) {
            hits.push(format!("{}: contains a listed term", rel(&f)));
        }
        if terms.hit(&rel(&f).replace(['/', '.'], " ")) {
            hits.push(format!("{}: the file name contains a listed term", rel(&f)));
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

/// Everything the generator writes for a few project kinds: the five spec texts, the report, the
/// exported lists and the names.
fn generated_texts() -> Vec<(String, String)> {
    let kit = crane_kit::Kit::load();
    let w = Wizard::parse(
        &crane_kit::read("wizards/configure-crane-std.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    let mut out = Vec::new();
    for kind in ["single", "two_cranes", "tandem", "slewing"] {
        let mut a = w.defaults(GENERATORS);
        a.insert("crane_kind".into(), json!(kind));
        for m in ["bridge", "crab", "hoist"] {
            a.insert(format!("motors_{m}_current_fast_a"), json!(12.0));
        }
        w.reconcile(&mut a, GENERATORS, &NoPicks);
        let params = w.params(&a, GENERATORS).unwrap();
        let made = run(&kit.files(), &kit.library, &crane_answers(&params)).unwrap();
        for p in made.projects {
            let t = &p.texts;
            for (n, text) in [
                ("example", &t.example),
                ("devices", &t.devices),
                ("drawing", &t.drawing),
                ("wiring", &t.wiring),
                ("cabinet", &t.cabinet),
                ("report", &p.report),
            ] {
                out.push((format!("generated {kind}/{} {n}", p.id), text.clone()));
            }
            for (n, text) in &p.lists {
                out.push((format!("generated {kind}/{} list {n}", p.id), text.clone()));
            }
            out.push((format!("generated {kind} name"), p.name.clone()));
        }
    }
    out
}

#[test]
fn a_generated_project_has_no_personal_or_site_shape_and_no_listed_term() {
    let texts = generated_texts();
    assert!(texts.len() > 20);
    let terms = term_list();
    let mut hits = Vec::new();
    for (what, text) in &texts {
        for (n, line) in text.lines().enumerate() {
            for kind in shapes(line) {
                hits.push(format!("{what}:{}: {kind}", n + 1));
            }
        }
        if terms.as_ref().is_some_and(|t| t.hit(text)) {
            hits.push(format!("{what}: contains a listed term"));
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

/// Entry names and text entries of the built crane kit add-on that the fixtures carry.
#[test]
fn the_built_kit_package_has_no_personal_or_site_shape_and_no_listed_term() {
    let dir = root().join("qa/fixtures/addons");
    let Ok(read) = std::fs::read_dir(&dir) else {
        return;
    };
    let terms = term_list();
    let mut hits = Vec::new();
    for e in read.flatten() {
        let p = e.path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if !(name.starts_with("crane-kit") && name.ends_with(".kcaddon")) {
            continue;
        }
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&p).unwrap()).unwrap();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let fname = f.name().unwrap_or_default().into_owned();
            let entry = format!("{name}!{}", fname);
            for kind in shapes(&fname) {
                hits.push(format!("{entry}: entry name {kind}"));
            }
            if terms
                .as_ref()
                .is_some_and(|t| t.hit(&fname.replace(['/', '.'], " ")))
            {
                hits.push(format!("{entry}: the entry name contains a listed term"));
            }
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut bytes).unwrap();
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            for (n, line) in text.lines().enumerate() {
                for kind in shapes(line) {
                    hits.push(format!("{entry}:{}: {kind}", n + 1));
                }
            }
            if terms.as_ref().is_some_and(|t| t.hit(&text)) {
                hits.push(format!("{entry}: contains a listed term"));
            }
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

/// Author and committer of the commits this branch adds to main: the owner's public alias with
/// the noreply address, never a personal name or mail.
#[test]
fn the_branch_commits_carry_the_public_alias_only() {
    let out = std::process::Command::new("git")
        .args(["log", "--format=%an <%ae>|%cn <%ce>", "origin/main..HEAD"])
        .current_dir(root())
        .output();
    let Ok(out) = out else {
        eprintln!("skipped: no git");
        return;
    };
    if !out.status.success() {
        eprintln!("skipped: no origin/main to compare with");
        return;
    }
    let terms = term_list();
    let mut bad = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        for who in line.split('|') {
            let ok = who.contains("noreply") || who.starts_with("Claude");
            if !ok || terms.as_ref().is_some_and(|t| t.hit(who)) {
                bad.push("a commit has an author or committer that is not the public alias or a noreply address".to_owned());
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
