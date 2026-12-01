//! Refusals in a row: the newest one stays on screen, the older ones go to
//! the log, and a different kind of message is not touched.

use super::Level;
use super::gate1_tests::Drive;

#[test]
fn refusals_in_a_row_show_only_the_newest() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.message(Level::Warning, "Check the page");
    d.app.message(Level::Error, "First file is not a part list");
    d.app.message(Level::Error, "Second file is too big");
    d.app.message(Level::Error, "Third file has no columns");
    let shown: Vec<&str> = d
        .app
        .messages
        .iter()
        .filter(|m| !m.dismissed)
        .map(|m| m.text.as_str())
        .collect();
    assert_eq!(shown, ["Check the page", "Third file has no columns"]);
    // All of them stay in the log.
    assert_eq!(d.app.messages.len(), 4);
}
