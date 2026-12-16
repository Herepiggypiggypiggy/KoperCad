# WS-10 Cross references: handoff

Updated 2026-10-14 23:30 UTC.

## State
- #31 and #89 merged. New PR from main on `claude/project-thread-mtm4pw`:
  compact contact image (kind dropped when EN 50005 numbers say it) and
  `Label.anchor` (Below for coils, Right for contacts), from the #93
  design review. WS-03 asked to add the anchor to canvas `SymbolNote`.
- Reference format stays `3.4` (DESIGN §3); a `/2.5` switch would be a
  Workflow-thread DESIGN change first.
- Main reviewer cse_016C9nTT8cN7voW8t1NQUG4W gets the head SHA after each push.

## Resume
```
git fetch origin claude/project-thread-mtm4pw main
git checkout claude/project-thread-mtm4pw
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --release -p novo-xref --example xref_scale   # ~11 ms / 10k symbols
```
CI (Actions) is down: the reviewer's local fmt/clippy/test run is the CI signal.

## Code map (crates/novo-xref)
- index.rs: XrefIndex::build (one pass, reading order = model's), label,
  labels_on_page, partners, all_references, contact_image, highlight,
  find (Project::search), issues, LiveXref (rebuild on revision change).
- link.rs: can_link, link_command -> Command::Batch of SetRole (or Replace
  when EN 50005 contact numbers must be renumbered) + Remove of a
  throwaway old device.
- nav.rs: Navigator (G cycle; only first jump enters history), JumpHistory.
- actions.rs: XrefAction ids/labels/shortcuts, for_symbol.
- function.rs: ContactKind classify via novo_symbols::Library or key name.
- tests/xref.rs: acceptance tests; examples/xref_scale.rs: timing.

## Who to talk to (send_message)
- Integration lead: cse_01FiLvRBKEcNNHbQEGhYyL1S (old one session_011PfTJ1QaP1JQJPwXcFnxBE idle)
- Main reviewer: cse_016C9nTT8cN7voW8t1NQUG4W
- Workflow (docs/DESIGN.md, acceptance list): cse_01JHYmmTDsVHDL7pEab8MGwy
- WS-02 data model: cse_01B1jpjzeDiXvWoBCsv1BWt9
- Canvas: cse_013KCL5cYRtSrq4yndv3Z7TD (agreed to draw labels; wants Label
  stable across rebuilds -> it is, keyed by SymbolId, PartialEq)
- App shell: cse_01AYuFPxz6eQReQdtzYKLMmW; WS-08 keys: cse_01TAFG6LPGy2WMwhJYXmxqxF
Roster: /mnt/project-files/coordination/threads.md

## Rules and decisions
- After reviewer says READY: no more pushes to that PR; follow-ups in a new PR from main.
- After every push: message the reviewer the new head SHA. Check PR is open
  before pushing.
- Until docs/DESIGN.md and #35 land: engine and commands only, no UI.
- No novo-core API changes from this thread (ask WS-02).
- The owner: NovoElectric is its own program; EPLAN items are problems to
  solve, not UI to copy. Right-click link is a fallback; primary is giving
  a contact its device (tag in place / drag onto coil).
- Contact limits read device props contacts.main/no/nc/co until WS-07.
- Reference format (DESIGN.md §3, WS-10 owns it): page.column `3.4` (no leading slash, Workflow agreed),
  `=A2/3.4` when the target page's structure differs from the reader's.
  Structure comes from core `Page.structure`; formatting is `Location::qualified`.
- Ctrl+K exact tag + Enter: XrefIndex::go_to_tag (main location + others).
- Commits end with Co-Authored-By + Claude-Session lines; PR body keeps
  the two-line attribution block first.
