# KOP-406 handoff

State: four lessons written, gates run, PR open from branch `claude/kop406-honest-numbers` (see PROGRESS.md for the head
SHA). Author KoperVonk; PR says Requested by KoperVonk.

Files: `assets/lessons/kop406-*/lesson.toml`; claims `crates/novo-app/src/app/lesson/claims_kop406_tests.rs` (7 tests,
registered in `assets/lessons/claims.toml`); walks `qa/scenarios/4460-4463-lesson-kop406-*.qa` (generated, regenerate with
`kopercad-cli lesson qa <id> --number <n>`) and `4464` (copy of 4463 with the revision typed by real input). Course lines:
`programmes.toml` (KOP-406 `path = "kop-406"`), `paths.toml` (`kop-406`), `baseline.txt` (four lines). The koper track is already
in `tracks.toml` on main.

W37 sources: none of the four lessons rests on a norm. Everything they state comes from the program's own text and code:
- Labels and sentences of Help > About the numbers: `crates/novo-app/src/app/model_labels.rs` (claims test 1).
- The heat solver's accuracy statement (4 to 5 % above the 2D housing rise flat with the grid, film read 30 mm out, mean air
  rise 10 to 18 % below, loss-data uncertainty, "No measured cabinet exists yet"): `crates/novo-cfd/src/cabinet/statement.rs`
  and `accuracy.rs`; the register `crates/novo-cfd/validation/references.txt` (measured cabinet `planned`) (claims tests 3 to 5).
- Heat panel words (Preliminary, Model estimate, Heat balance, assumed / catalogue / typed by you / measured):
  `view3d/heat_view.rs`, `heat/mod.rs`, `heat/shell.rs` (claims test 7).
- Safety and EMC limits on screen: `novo_safety::DISCLAIMER`, `novo_emc::picture::DESIGN_AID`, `novo_emc::NOT_CHECKED` (claims test 6).
IEC 60890 is named only because the app's own statement names it; no clause, constant or limit from it is taught.

Traps found: (1) `nav.show_cabinet` (View > Show in Cabinet) needs a device selected; the Cabinet is opened with `view.cabinet`
(the top bar button `switcher.cabinet`). (2) The Cabinet Heat panel starts its own run (Auto) at Thorough quality, which in a
software-rendered walk has not finished after minutes, so a step may not rely on a finished result: the lessons ask only for what
is on screen from the first frames (Preliminary, Model estimate, Setup words) and treat the Heat balance line as a question. (3) At
1366x768 the Learn card above the Heat pane leaves about 330 px: keep predict steps to one-line answers and a short title. (4) The
Safety and EMC windows pile up unless the lesson tells the learner to close them. (5) A reading step takes no `pause`.

Resume: `scripts/qa.sh run qa/scenarios/4460-lesson-kop406-exact-or-estimate.qa --out <fresh dir>` (and 4461-4464), then read the shots.
