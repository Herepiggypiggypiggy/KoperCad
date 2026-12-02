//! Guards the command table, the Dutch aliases and the default keymap: the
//! full dump must equal `snapshots/command-table.txt`, byte for byte, so a
//! restructure of `commands` or `language` cannot change a command id, a
//! label, a keyword, a verb, an order or a default key.
//!
//! After an intended change (a new command), regenerate the file with
//! `UPDATE_SNAPSHOT=1 cargo test -p novo-workflow --test command_table_snapshot`.

use novo_workflow::commands::{COMMANDS, GROUPS};
use novo_workflow::keymap::Keymap;
use novo_workflow::language::{DUTCH, DUTCH_ARGUMENTS};

fn dump() -> String {
    let mut out = String::new();
    out.push_str("# groups\n");
    for g in GROUPS {
        out.push_str(&format!("{g}\n"));
    }
    out.push_str("# commands\n");
    for c in COMMANDS {
        out.push_str(&format!("{c:?}\n"));
    }
    out.push_str("# default keys\n");
    for b in Keymap::workflow().bindings() {
        out.push_str(&format!("{b:?}\n"));
    }
    out.push_str("# dutch\n");
    for a in DUTCH {
        out.push_str(&format!("{a:?}\n"));
    }
    out.push_str("# dutch arguments\n");
    for a in DUTCH_ARGUMENTS {
        out.push_str(&format!("{a:?}\n"));
    }
    out
}

#[test]
fn command_table_and_keymap_match_the_snapshot() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/snapshots/command-table.txt"
    );
    let now = dump();
    if std::env::var_os("UPDATE_SNAPSHOT").is_some() {
        std::fs::write(path, &now).unwrap();
        return;
    }
    // A Windows checkout may turn the file's line ends into CRLF.
    let want = std::fs::read_to_string(path)
        .expect("snapshot file")
        .replace("\r\n", "\n");
    // Compare line by line first so a failure names the first difference.
    for (i, (a, b)) in now.lines().zip(want.lines()).enumerate() {
        assert_eq!(a, b, "snapshot differs at line {}", i + 1);
    }
    assert_eq!(now.lines().count(), want.lines().count(), "line count");
    assert_eq!(now, want);
}
