//! Dirty-flag audit (T15): `Document::is_dirty` may be cautious (say dirty when
//! the state happens to equal the saved one) but must never say clean while the
//! project differs from the saved state, whatever mix of edits, undo, redo,
//! amended steps, history limits and cleared history came before.

use novo_core::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// The project as text without the id counter: undo gives the ids back to the
/// model's content but the counter only grows, which is not a user-visible
/// difference.
fn content(doc: &Document) -> String {
    doc.project()
        .to_json()
        .lines()
        .filter(|l| !l.contains("\"next_id\""))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn clean_never_hides_a_difference_from_the_saved_state() {
    for seed in 0..40u64 {
        let mut rng = Rng(seed * 7919 + 1);
        let mut doc = Document::default();
        let mut saved = content(&doc);
        let mut n = 0;
        for step in 0..120 {
            match rng.next() % 100 {
                0..=39 => {
                    n += 1;
                    doc.transact("Add", |tx| tx.add_page(format!("P{n}")))
                        .unwrap();
                }
                40..=49 => {
                    n += 1;
                    doc.amend_last("Add", |tx| tx.add_page(format!("P{n}")))
                        .unwrap();
                }
                50..=64 => {
                    let _ = doc.undo().unwrap();
                }
                65..=79 => {
                    let _ = doc.redo().unwrap();
                }
                80..=88 => {
                    doc.mark_saved();
                    saved = content(&doc);
                    assert!(!doc.is_dirty(), "seed {seed} step {step}: clean after save");
                }
                89..=94 => doc.set_history_limit(1 + (rng.next() % 6) as usize),
                _ => doc.clear_history(),
            }
            if !doc.is_dirty() {
                assert_eq!(
                    content(&doc),
                    saved,
                    "seed {seed} step {step}: flagged clean but differs from the saved state"
                );
            }
        }
    }
}

#[test]
fn undoing_back_to_the_saved_step_is_clean_and_beyond_it_is_dirty() {
    let mut doc = Document::default();
    doc.transact("A", |tx| tx.add_page("A")).unwrap();
    doc.mark_saved();
    doc.transact("B", |tx| tx.add_page("B")).unwrap();
    assert!(doc.is_dirty());
    doc.undo().unwrap();
    assert!(!doc.is_dirty());
    doc.undo().unwrap();
    assert!(doc.is_dirty());
    // A new edit after undoing past the save: the saved state is gone.
    doc.redo().unwrap();
    doc.undo().unwrap();
    doc.transact("C", |tx| tx.add_page("C")).unwrap();
    assert!(doc.is_dirty());
}

#[test]
fn forget_redo_drops_the_undone_step_and_keeps_the_earlier_one() {
    let mut doc = Document::default();
    doc.transact("A", |tx| tx.add_page("A")).unwrap();
    let after_a = content(&doc);
    doc.transact("B", |tx| tx.add_page("B")).unwrap();
    doc.undo().unwrap();
    assert!(doc.can_redo());
    doc.forget_redo();
    assert!(!doc.can_redo());
    assert!(doc.redo().unwrap().is_none());
    assert_eq!(content(&doc), after_a);
    assert!(doc.can_undo());
    assert!(doc.undo().unwrap().is_some());
}

/// Saved with B, then B taken back and forgotten: the file still has B.
#[test]
fn forgetting_the_saved_step_leaves_the_document_modified() {
    let mut doc = Document::default();
    doc.transact("A", |tx| tx.add_page("A")).unwrap();
    doc.transact("B", |tx| tx.add_page("B")).unwrap();
    doc.mark_saved();
    doc.undo().unwrap();
    doc.forget_redo();
    assert!(doc.is_dirty());
    // Another edit lands on the same depth as the saved one and is not clean.
    doc.transact("C", |tx| tx.add_page("C")).unwrap();
    assert!(doc.is_dirty());
}
