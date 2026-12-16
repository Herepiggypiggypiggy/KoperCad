# Factory builder site core: handoff

State 2026-12-16: PR 2975 adds the empty crate (branch claude/project-thread-kzbk9d). The S1 PR is stacked on it (branch claude/s1-module-interface-kzbk9d): `crates/novo-site/src/interface/` (ids, port, descriptor, validate) and `src/matcher/` (pair, group, proposal, mod with `mirror`, `self_test`, `connect_ports`), tests in `crates/novo-site/tests/` with TOML fixtures under `tests/data/`.

Split with other threads: S3 owns `src/model/`, S4 owns `src/standin/`; lib.rs holds module lines only.
Resume: `cargo test -p novo-site`, `cargo clippy -p novo-site --all-targets -- -D warnings`.
Traps: tolerance constants (10 % voltage, 25 mm transfer height) and efficiencies live in `matcher/pair.rs` and are documented in `docs/design/site-modules.md`; keep both in step. Edition 2024 clippy wants let-chains. Commit author KoperVonk; PR "Requested by" line says KoperVonk.
When S1 merges tell the coordinator so D1-D7 start.
