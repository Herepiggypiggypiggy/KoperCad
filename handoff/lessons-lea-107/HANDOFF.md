# LEA-107 lessons (hazard intro, two channels): handoff

Branch `claude/project-thread-gxwjko` (kopercad). Files: `assets/lessons/lea107-first-measure/`, `assets/lessons/lea107-two-channels/` (project.json = the repaired two-channel e-stop, copy of `safety-circuit/finished.json`), QA walks `qa/scenarios/28270-lesson-lea107-first-measure.qa` and `28272-lesson-lea107-two-channels.qa` (my block 28270-28279), path `lea-107-more` in `paths.toml` (temporary: a lint rule needs every lesson in a path, and the safety lane owns the course's own path).

Resume: `touch crates/novo-app/build.rs`; `kopercad-cli lesson lint --warnings`; `lesson quality --strict`; `lesson qa <id> --number <n>` regenerates a walk (a stale one fails a test); run with `scripts/qa.sh run <file> --out <fresh dir>`.

Traps found
- The simulator does not model a safety relay (`iec/safety/relay` S11..S34 has no live behaviour): a live reset on the two-channel drawing pulls nothing in. The lesson therefore reads the drawing and predicts, it never runs live. Do not add a live step until a relay model (Cogs or engine) exists.
- A `point` ring zooms the view to 106 % and cuts the circuit at 1366x768; the select steps use hints instead.
- `view.fit` fits the sheet, not the circuit: it changed nothing.
- `lesson quality` `[hold]` treats every S device as a push button; an emergency stop toggles by a click on a green circle, so no step here clicks it (live was dropped).
- Keep a predict step's `why` under ~160 characters: at 1366 with the Inspector open the card cuts it.

Norm-derived statements (W37) and sources
- Order of measures: design, then guards, then information; the emergency stop as a complementary measure: ISO 12100:2010 6.1 and 6.3.5.2, `handoff/norms/iso-12100-2010-reading.md`.
- Two-channel behaviour (relay stays off with one channel open; a stuck single-channel contact loses the stop silently) is the safety relay's own behaviour, taught as a prediction; no clause number is quoted.

## Update 2026-12-17
The simulator now models the safety relay (PR 2990), so lea107-two-channels runs live. See PROGRESS.md for the walks (28272 generated, 28273 hand-edited) and traps. Head 9be2ddc0 plus this handoff; evidence /mnt/project-files/qa/pr2951-9be2ddc0/.
