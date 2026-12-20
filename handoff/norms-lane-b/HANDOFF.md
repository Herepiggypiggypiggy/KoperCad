# Handoff: norms lane B

Branch `claude/project-thread-ucelct` (work started on top of lane A PR 2518, head 805b8e9; open the PR only after 2518 merges, from main).
Verified by the norms review thread against NEN-EN-IEC 60204-1:2018 (Dutch) and the OCR copy of IEC 61439-1:2020 on 2026-12-07; private summaries in the project mount `handoff/norms/`.

Where the user finds it: Check > Standards check (four new IEC 60204-1 rules, in the compliance document too); Check list "Wire size at terminal" for the Annex A range.

Resume
- `cargo test -p novo-checks --no-fail-fast` (rules in `crates/novo-checks/src/standards/shared/conductors.rs`, tests in `tests/standards/iec.rs` and `tests/terminal_range.rs`).
- New project inputs: `standards.iec60204.min_mm2_*` and `max_drop_pct` overrides; terminal `feed` potential for supply terminals.

Traps
- Every IEC rule needs an `IEC_CLAUSES` entry and, when it has a `verify` note, a `provenance::BASIS` entry (tests enforce both) and a fix hint in `document.rs`.
- The golden machine in `tests/standards/golden.rs` now states wire lengths (voltage-drop rule is unknown without them).
- PE terminal rule treats `PE` followed by digits as PE.
