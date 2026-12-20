# KOP-410 / Koper thesis: handoff (2026-12-15)

Branch claude/kop410-teach-it in Herepiggypiggypiggy/kopercad, from main 334c5bd. Commit author KoperVonk <60359643+Herepiggypiggypiggy@users.noreply.github.com>. PR body starts with the attribution lines of the project; says "Requested by KoperVonk".

Files: assets/lessons/{kop410-write-a-lesson,kop410-pass-the-gates,kop410-run-a-review-for-a-junior,koper-thesis,koper-selfcheck}/lesson.toml; paths.toml (kop-410, koper-thesis), programmes.toml (KOP-410 path, koper capstone + selfcheck), tracks.toml + tests/repo_lessons.rs (copied from PR 2896), baseline.txt, claims.toml, crates/novo-app/src/app/lesson/claims_kop410_tests.rs, qa/scenarios/4500-4502 and 4510-4511.

Gates run: lint 0 errors, `lesson quality --strict` 0 findings on all five, drift clean, replay tests pass, claims tests pass, novo-learn tests pass, example_drawings pass.
Commands: `export CARGO_TARGET_DIR=/home/user/target; cargo build -p novo-cli`; `kopercad-cli lesson lint --warnings | grep kop410`; `cargo test -p novo-app --lib claims_kop410`; `scripts/qa.sh --only kop410 --out <dir>` (apt-get install openbox mesa-vulkan-drivers libxkbcommon-x11-0 first).
Traps: braces in lesson text are markup (never write toml samples in text); `add_hints` style scripts must not match "manual =" inside text; a step id `solve` is fine; 12 steps max for scorecard shape; 3 minutes a step.
Norms (W37): none quoted. Nothing in these lessons rests on a standard.
Conflicts expected with PR 2896: paths.toml (mine inserted before fault-finding), programmes.toml (different lines), baseline.txt (regenerate with `lesson baseline --update`).
Coordinator Koper lead: cmsg_01TV2QyH4AYw9X2aTmgUsuhC8dhyyb1xQcwcFiewVkAXsD.
