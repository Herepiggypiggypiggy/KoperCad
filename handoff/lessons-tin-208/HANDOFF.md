# TIN-208 handoff (rewritten 2026-12-15)

Branch claude/project-thread-fzc96i in the kopercad repo. Build: `export CARGO_TARGET_DIR=/home/user/tgt`. Gates run: lint, quality --strict (0 findings each), baseline updated, claims tests, replay (`cargo test -p novo-app --lib lesson`), example_drawings, novo-learn, clippy -D warnings, fmt. Full workspace tests: see PROGRESS.

Resume
- Lessons: assets/lessons/tin208-*/lesson.toml. After editing run `touch crates/novo-app/build.rs` (embedded lessons win over KOPERCAD_LESSONS).
- Walks: `scripts/qa.sh run qa/scenarios/29580-lesson-tin208-cable-drop.qa --size 1366x768 --out <FRESH dir>` (the path, not the id; always a fresh out dir). The 1920 walks end in b-files with their own coordinates.

Traps found by the walks (all fixed in the lessons)
- Tick steps auto-advance after about 10-15 s; clicking Next right after the tick skips a step. The walks wait 12-20 s and press Next only on manual steps.
- Coordinates move with the Inspector scroll and the canvas pan: take a shot before clicking a box. A missed box plus ctrl+a selects all 68 objects.
- The Calculations window (760-1050 px) covers the drawing and the Q10 breaker: lesson 2 tells the learner to fold it with the arrow left of its title.
- The line "Smallest passing section" sits at the bottom of the row: lesson 1 says to scroll the window to it.
- Wire 16 (supply arrow to -Q1) shows no wire Inspector when clicked first; wire 17 does. Lesson 4 uses wire 17 and tells the learner to pick -Q1 first so the Inspector opens. Possible app bug: wire selection alone does not open the Inspector.
- Lesson 3 sets Rated current 6 A, below the part's 7 A setting range; the step says so.
- pump-station needs inputs everywhere: Q1/Q2 lack rated current and lengths, Q10 lacks breaking capacity and curve. The lessons make the learner type them.

Norm-derived statements (W37) and their source
- A C breaker trips instantly between 5 and 10 times In (lesson 2: 30 to 60 A for 6 A): handoff/norms/iec-60898-1-2019-reading.md (curve table).
- 6 kA as a common rating of a small breaker (lesson 2): same reading notes, Icn values. Presented as "common", no clause number in the lesson.
- Everything else (drop, Iz, minimum fault, trip time, 77 A to 545 A) is the engine's own planning model; the Calculations window prints its clause names (IEC 60364 parts). No NEN 1010 value, no 61008/61009, no NEN 3140 content is quoted.

Contacts: safety thread ...29cdNhBwQYrtWLav14cSaZ (QA split, no reply yet), Tin lead ...7ssDGLYUies4UvT16rn1e6, advanced power ...4xahwMmVm1V3rzhTRY5kzJ (ALU-307).

## Walk traps (learned 2026-12-17)
- Inspector box positions depend on the Learn card height, which changes per step and per main merge: take a shot after each action step and read the box y from it; never copy coordinates between steps or sizes.
- A missed box click followed by `key ctrl+a` selects every object and typing then edits all wires. A plain pass can hide it: look at the status bar ("68 selected") in the shots.
- `expect "<number>"` also matches the lesson card text: expect a string that only the engine row shows (e.g. "4.47 / 5 %").
- A ticked action step auto-advances after about 10-15 s; do not expect the next counter after 4 s.
- Remaining brief G1 (transformer, busbar, assembly) goes in a NEW PR from main, QA numbers 29584-29599.
