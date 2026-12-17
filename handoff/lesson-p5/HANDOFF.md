# Handoff: lesson pipeline lane P5

Branch `claude/project-thread-gqut9f` on herepiggypiggypiggy/kopercad (from main 542a05e, PR 2665 merged).

Code:
- `crates/novo-learn/src/grade.rs`: gate names (`checks safety cabinet heat calcs`), `Grade`, `GradeRecord`.
- `crates/novo-learn/src/programme.rs`: `Programme`, `Course`, standings, `Progress::award`, tests with a stub capstone.
- `check.rs`: `Check::Gate`, `Facts.gates`. `lesson.rs`: `Kind::Capstone`, `Kind::Selfcheck`, `grade` list; selfcheck takes no hints.
- `progress.rs`: `grades` and `programmes` (both `#[serde(default)]`, file format stays 1); a graded lesson is
  completed only when no step was skipped ("Do it for me" is Skip and never passes).
- `crates/novo-app/src/app/learn/gates.rs`: measures the gates on the open project (heat is an estimate).
  Measured only while a graded lesson runs, cached by project revision.
- `learn/suite/programme.rs`: Programme page; `suite.rs` rail section "Programmes", chips, `Section::Programme`.
- `assets/lessons/programmes.toml`, `lead-capstone`, `lead-selfcheck` (drafts), strings in `ui.toml`.

Status: PR 2684 un-drafted, waiting for reviewer and the the owner OK for the engine change.
Resume: `CARGO_TARGET_DIR=/tmp/tgt cargo test -p novo-learn -p novo-app --lib learn`.
Traps: graded steps use `manual = "..."` (the replay cannot solve a whole project). Gate probes live in the app
because they need novo-checks, novo-thermal and novo-examples; novo-learn stays pure.
Evidence: only on the mount (`qa/pr<N>-<sha8>/`), never in the repo.
