# TIN-207 handoff (2026-12-16)

Branch `claude/project-thread-w4x9e5` in the kopercad repo; build with `export CARGO_TARGET_DIR=/home/user/tgt CARGO_INCREMENTAL=0`.
Files: `assets/lessons/tin207-{risk-estimate,estop-circuit,check-yourself}/lesson.toml`, path `tin-207-circuits` in
`paths.toml`, claims in `claims.toml` + `crates/novo-app/src/app/lesson/claims_tin207_tests.rs`, walks
`qa/scenarios/29555*` (estop, hand-patched), `29556*` (risk), `29557*` (check-yourself).

Resume
- After editing a lesson: `touch crates/novo-app/build.rs`, rebuild (the app embeds lessons).
- Gates: `kopercad-cli lesson lint`, `lesson quality --strict`, `lesson baseline --update`, `cargo test -p novo-learn`,
  `cargo test -p novo-app --lib lesson` (replay + claims), clippy, fmt.
- Walks: `KOPERCAD_BIN_DIR=$CARGO_TARGET_DIR/debug scripts/qa.sh run qa/scenarios/<file> --size 1366x768 --out <fresh dir>`.
  QA box needs `apt-get install openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0`.

Traps found
- hoist-basic -S0 has TWO symbols (operator 11/12 and a contact 21/22): `select = "-S0"` selects both and the
  `selected` check never ticks; use `select = "-S0:11"` and `click_device -S0` / a coordinate click in walks.
- `page =` takes the page name or title; hoist-basic page "4" is the control page.
- `set_property` only takes calculation inputs (numbers); station and label_symbol are typed in the Inspector, so
  those steps are `manual` with an `expect` field check (`is_set = true`).
- Inspector sections (Operator) fold per selection; scroll wheel `line` is about 2 px, so -300 goes to the bottom and
  about +330 comes back to Operator at 1366. The Standards check report is long: the emergency stop rows are about
  two thirds down (`scroll 350 500 -820 line` in the expanded window).
- `wait N` counts frames, not seconds; a section toggle needs `wait 20` before the shot.
- Italic markdown (`*text*`) shows its asterisks in the Learn card; do not use it.
- Standards check docked beside Inspector and the Learn card leaves the Inspector 130 px at 1366: the lesson tells
  the learner to close the window after ticking (the tick stays).

Contacts: safety lane ...29cdNhBwQYrtWLav14cSaZ (owns machine-safety-1 and QA 29550-29554), Tin lead ...7ssDGLYUies4UvT16rn1e6.
