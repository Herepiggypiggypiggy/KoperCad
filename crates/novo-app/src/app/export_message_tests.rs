//! Every message that says a file was written names that file (`message_file` or `raise` with
//! the path). Without it a lesson step that waits for the export never ticks (alu-315 step 7)
//! and the message has no "Open folder" button.
use std::path::Path;

/// The calls that report without a file but whose text says one was written.
fn silent_reports(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.contains("self.message(") {
            continue;
        }
        let call = lines[i..lines.len().min(i + 4)].join(" ");
        let call = call.split(");").next().unwrap_or_default();
        if ["format!(\"Exported ", "format!(\"Wrote ", "\"Exported "]
            .iter()
            .any(|said| call.contains(said))
        {
            found.push(i + 1);
        }
    }
    found
}

fn walk(dir: &Path, wrong: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.to_string_lossy().into_owned();
        if path.is_dir() {
            walk(&path, wrong);
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            wrong.extend(
                silent_reports(&source)
                    .iter()
                    .map(|line| format!("{name}:{line}")),
            );
        }
    }
}

#[test]
fn every_export_message_names_its_file() {
    let mut wrong = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut wrong,
    );
    assert_eq!(wrong, Vec::<String>::new(), "use `message_file`");
}

#[test]
fn the_check_sees_a_silent_report() {
    let bad = "self.message(\n    Level::Info,\n    format!(\"Exported {} rows\", n),\n);";
    assert_eq!(silent_reports(bad), vec![1]);
    assert!(silent_reports("self.message_file(format!(\"Exported {x}\"), x);").is_empty());
}
