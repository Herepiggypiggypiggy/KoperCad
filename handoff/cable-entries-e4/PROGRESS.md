2026-12-08 08:40 UTC E4 built: adapter, Entries tab, plate and 3D glands, Ask Claude actions; tests green; QA 26200/26201 pass at 1366x768 and 1920x1080; waiting for #2576 before the PR.
2026-12-08 09:05 UTC E4: 3D click-to-move for glands, arrow stub, clippy clean, QA 26200/26201 pass again; still waiting for #2576.

- 2026-12-08: CI fixes (fmt, command snapshot, golden hash), main merged (E3 `depth`, tab field and Ask Claude `depth`), gate on head cac2cd01: 114 runs 0 failed, 30 findings as clean main d7c20705; 26200 guard fails on main. Evidence qa/pr2581-cac2cd01/. Lesson: a shared target dir across worktrees leaves a stale lesson embed or rlib; run `cargo clean -p novo-app` (and changed crates) before a gate.
