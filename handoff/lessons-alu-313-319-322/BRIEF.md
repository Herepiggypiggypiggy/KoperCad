# Brief: Aluminium courses ALU-313 Retrofit, ALU-322 Elegant design II, ALU-319 Documentation II
Thread: "Write Aluminium retrofit, design and docs". The owner, 13:42Z: write everything in parallel, to the rules, pipeline and very high quality.

## Scope (docs/learning/CURRICULUM.md s3; 4 to 8 lessons per course, 8 to 12 steps, about 5 to 8 minutes each)
- ALU-313 Retrofit: document an existing machine, import and compare, reuse parts, change with revisions, minimal-downtime cut-over. Path `alu-313`.
- ALU-322 Elegant design II: large projects, structure tree, function groups, locations, templates, reuse across a plant. Path `alu-322`.
- ALU-319 Documentation and standards II: technical file, instructions for use, drawing standards, naming at project scale, traceability and records. Path `alu-319`.
Every lesson teaches a real feature that exists on main today (verify the command, anchor and what the engine does; say what is an estimate). Anything the app lacks: `status = "early"` plus a GAP note, reported, never faked.

## Names and numbers
- Lesson ids `alu-<course>-<topic>` (alu-313-..., alu-319-..., alu-322-...), track `aluminium` (added to tracks.toml), `order` = course number * 10 + n (3131, 3132, ...).
- QA scenario numbers: 313 uses 31300-31399, 319 uses 31900-31999, 322 uses 32200-32299 (checked free on main 2026-12-15).
- Folder for notes: /mnt/project-files/handoff/lessons-alu-313-319-322/ and handoff/lessons-alu-313-319-322/ in the repo (ROADMAP, HANDOFF, PROGRESS).
- Commit author KoperVonk <60359643+Herepiggypiggypiggy@users.noreply.github.com>; the real name never appears anywhere.

## Rules (cite the rule id when you fix something)
docs/learning/PIPELINE.md on main (sections 1 to 6, quality checks) AND section 10 W1 to W36 on branch origin/lessons-2688 (`git show origin/lessons-2688:docs/learning/PIPELINE.md | sed -n 262,350p`). Model lessons: `git show origin/lessons-2688:assets/lessons/first-reading/lesson.toml` and the other first-* lessons. Format: docs/design/learning-modules.md and assets/lessons/README.md. Highlights: one action per step; text about 200 chars, never over 400; `how` lines; a pointer; honest `expect` false on entry; a `solve` for every action step or a `manual` reason; Dutch twin of every title, text and how line; summary and summary_nl 20+ characters; last step is a reading step of 40+ characters; no `finished` for lessons that do not change the drawing; `{key:...}` and `{ui:...}` markup, never bold controls; spec-built base (`project = "@example:<id>"` or `@blank`), never a frozen project.json; numbers a lesson quotes get a claims test; no diagonal wires and no overlapping labels in anything the lesson draws; a hidden fault stays hidden; rings agree with what the solve places.

## Shared files (edit with the Edit tool only, never rewrite; re-read first; three authors work at once)
- assets/lessons/paths.toml: append your own `[[path]]` (id `alu-313` etc.) at the END of the file.
- assets/lessons/programmes.toml: add `path = "alu-313"` to your own course row only.
- Do NOT run `lesson baseline --update` or `lesson quality --update`; the thread lead does that once at the end. Use `lesson scorecard` and `lesson quality --strict <id>` to read.
- Do not commit or push; the thread lead commits. Do not touch other tracks' lessons.
- Claims tests: put yours in your own new file `crates/novo-app/src/app/lesson/claims_alu<course>_tests.rs`; the lead registers the three modules once (tell the lead the file names). List entries for assets/lessons/claims.toml in your COURSE notes file, the lead adds them.

## Build and test (one shared target dir, lock waits are normal)
export CARGO_TARGET_DIR=/home/user/target. `touch crates/novo-app/build.rs` after editing any lesson, then `cargo test -p novo-app every_shipped_lesson` (replay), `cargo test -p novo-learn`, `cargo run -p novo-cli -- lesson quality --strict <id>`, `lesson scorecard`, `lesson drift`, `lesson lint --warnings`. QA walks: `kopercad-cli lesson qa <id> --number <n>` then `scripts/qa.sh run qa/scenarios/<n>-lesson-<id>.qa --out /home/user/qa-out/<name>` at 1366x768 and 1920x1080 (Xvfb, openbox and mesa-vulkan are installed). VIEW every screenshot with the Read tool and say what you saw per step. Real input: ring clicks, holds for push buttons, never "Do it for me".
Each lesson ends with its own notes in COURSE-<n>.md in the handoff folder: what the lesson teaches, which real feature, gaps, the walk findings per step and how each was fixed (with the W rule).
