# Handoff: restructure lane 5e

Branch: claude/project-thread-5vo37h (one PR per file, new branch name per PR).
Current: workpack.rs split into crates/novo-pdf/src/workpack/{mod,helpers,hand_template,rail,card,tables,cover}.rs plus test files rail_strip_tests.rs, tests.rs, overview_tests.rs (module names kept so test paths are identical, 22 tests).
Method: cut line ranges with sed, `use super::*;` in each child, items `pub(super)`, mod.rs re-exports `pub use` the old public items and `pub(crate) use` clip/dashed/rect. Then cargo fmt, build --tests, test -p, clippy -D warnings.
Reviewer routing: even PR number -> even lead and Main A, odd -> odd. Coordinator relays.
