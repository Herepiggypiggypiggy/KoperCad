# KOP-407 handoff

State: four lessons written, gates run, PR open from branch `claude/kop407-standards-judgement` (see PROGRESS.md
for the head SHA). Author KoperVonk; PR says Requested by KoperVonk.

Files: `assets/lessons/kop407-*/lesson.toml`; claims `crates/novo-app/src/app/lesson/claims_kop407_tests.rs` (6 tests,
registered in `assets/lessons/claims.toml`); walks `qa/scenarios/4470-4473-lesson-kop407-*.qa` (generated, regenerate with
`kopercad-cli lesson qa <id> --number <n>`) and the hand-written real-click waive walks `4474` (1366x768) and `4475` (1920x1080).
Course lines: `programmes.toml` (KOP-407 `path = "kop-407"`), `paths.toml` (`kop-407`), `tracks.toml` (`koper`, same text as the
KOP-401 PR 2896, so the two merge without conflict), `baseline.txt` (four lines).

W37 sources (every norm-derived statement and where it comes from; all private summaries are in handoff/norms/):
- Colour rule is a recommendation and cable cores may deviate: the app's own basis note `iec.colours` in
  `crates/novo-checks/src/standards/provenance.rs` (read in NEN-EN-IEC 60204-1:2018, Dutch edition, 2026-12-07). Claims test checks the note.
- Four methods against an insulation fault (a to d) and the purpose (no unintended start, no dangerous movement, no machine that
  cannot be stopped): iec-60204-1-2018-control-circuits.md section 9.4.3.1.
- Control supply transformer with the exception for one motor starter and at most two control devices: same file, 9.1.1.
- An emergency stop is an extra protective measure and whether it is needed comes from the risk assessment: same file 9.2.3.4 and
  iso-12100-2010-reading.md 6.3.5.2 ("only if the assessment needs it").
- Nameplate content is a gap to fill, not a deviation: iec-60204-1-2018-docs-marking.md 16.4.
- Order design, safeguard, information and information being the weakest: iso-12100-2010-reading.md 6.1, 5.5.3, 6.4; the app's
  measure kinds (Safe design, Safeguard, Information) are in `novo-checks/src/risk.rs`, claims test checks the order.
- The four tests for a deviation and the five parts of a good reason are the lesson author's method, not norm text; the lessons say so
  by calling them tests, not requirements. No clause numbers are quoted except 13.2.4 in the sample reason text (the colour rule).

Traps found: (1) a lesson that shows the Issues list needs `show_problems = true`; (2) the generated walk cannot right-click a list
row, so waive steps run as "Do it for me" there and 4474/4475 do them by real input; (3) a `manual` step with no `solve` blocks the walk
(no "Do it for me" button on a reading step, and an expect step with `manual` shows Skip step): reading steps carry no `manual`, an action
step carries a `solve`; (4) the Standards check window stacks under the Learn card at 1366x768 and pushes answer buttons below the fold:
predict steps come before the window opens and the tick step tells the learner to close it; (5) a waiver covers one problem, and net L3
has two identical grey findings, so the lessons waive L1 and L2 only.

Resume: `scripts/qa.sh run qa/scenarios/4470-lesson-kop407-read-for-intent.qa --out <fresh dir>` (and 4471-4475), then read the shots.
