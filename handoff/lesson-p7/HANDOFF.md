# Handoff: lesson pipeline lane P7

Branch claude/project-thread-vot3qh (kopercad). Code: crates/novo-examples/src/defects.rs (+ defects/tests.rs), examples/{motor-starter,pump-station}/defects.toml, crates/novo-cli commands/example.rs `defects`.
Resume: `CARGO_TARGET_DIR=/tmp/tgt cargo test -p novo-examples --lib defects`, then `kopercad-cli example defects pump-station -o /tmp/f.kopercad`.
Design: edits are data applied to a fresh build through Document commands (no second example registered, clean goldens untouched). Grader matches by subject (full tag or product-level short name) and optional kind; one defect per finding, extras are false. Score = percent found - 10 per false.
Traps: a defect edit that no longer applies fails the plant loudly (test covers it); the motor starter has no spec folder, so edits are post-build, not spec edits. Heat defect uses `power_loss_w`; EMC defect uses `emc.bonded`.
Review: reviewer and lead per coordinator routing; see PROGRESS.md for the PR number.
