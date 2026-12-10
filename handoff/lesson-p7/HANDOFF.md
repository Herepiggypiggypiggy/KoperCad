# Handoff: lesson pipeline lane P7

PR 2686 (defects engine, CLI) merged. Follow-up branch claude/p7-review-screen: the Design review window.
Code: crates/novo-app/src/app/design_review/ (mod.rs, tests.rs), command `help.design_review` (novo-workflow commands/help_learn.rs, homes.rs PANEL_BUTTONS "Learn window"), button in the Learn window footer (learn/suite.rs, ui.toml key `design_review`), state in `wb.engineering.design_review`, drawn from frame.rs. `open_built` in example/mod.rs is now pub(in crate::app).
Where the user finds it: Learn window footer "Design review", or Ctrl K "Design review". No Help menu row: the Help menu is at its row ceiling (15).
Flow: pick motor starter or pump station, "Open flawed project" (untitled project, clean build + planted defects), file findings (subject, kind, text; "Use selection" takes the selected device), Grade, "Show what I missed" names the misses. "Copy findings" gives the file `kopercad-cli example defects <id> --grade` reads.
QA: qa/scenarios/26900-design-review-window.qa (1366) and 26900b-...-1920.qa; the 1920 one clicks TextInput #2 because the Pages panel search is #1 there.
Traps: qa-select says full (novo-theme rule and a new module with no rule); icon glyph for remove is phosphor X, a plain "✕" renders as a box in egui; cargo fmt rewraps an unrelated row in novo-theme presentation.rs, keep that hunk out.
