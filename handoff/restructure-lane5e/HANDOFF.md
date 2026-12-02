# Handoff: restructure lane 5e

State: nine PRs merged (see ROADMAP). No PR of this lane is open. cfd solver.rs and parts cadmatch.rs are blocked by open PRs #2239 and #2238; check `gh api repos/herepiggypiggypiggy/kopercad/pulls/<n>` before starting.

Method (works for src and for test binaries): cut line ranges per topic with a script that backs each start up over doc comments and attributes; child files start `use super::*;`; private items become `pub(super)` (never on trait-impl methods); private struct fields used across siblings become `pub(super)`; items that were `pub(super)` in a file that becomes a folder need `pub(in crate::<parent>)`; mod.rs re-exports with `pub use` (public) or `use child::*` (private). Tests: keep module bodies in files, module paths change but counts stay. Then `cargo fmt --all` (run it on all, `-p` skipped files once), `cargo test -p <crate>`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo check --workspace --tests` for public crates.
Test binaries: `tests/<name>/main.rs` keeps `cargo test --test <name>` working.
Traps: `cargo clippy` fails on main on a `refuse` dead-code warning in novo-editor/src/tool.rs (not this lane). Reviewers need heads reported to the coordinator, PR parity decides lead and reviewer.
