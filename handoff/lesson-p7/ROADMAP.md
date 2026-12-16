# Lesson pipeline lane P7: defect projects

Scope: `defects.toml` per example, the review grader, `kopercad-cli example defects <id>`, the in-app review window (docs/learning/PIPELINE.md s9).

Done: planter and grader (`novo-examples/src/defects.rs`), motor-starter and pump-station, six defects each, CLI (PR 2686 merged); in-app Design review window `help.design_review` (this PR).
Next, in order: (1) a `design-review` lesson kind that uses the grader (P5 programme layer); (2) KOP-401 course text, HELD until the owner has reacted to the first Lead lessons (coordinator, 2026-12-09); (3) more defect projects (conveyor, plc-cabinet, MCC) with defects the gates can see; (4) tie each defect to the check or gate that should catch it; (5) free-text findings (keywords) in the grader.
Open question: should findings persist in the project file? Today they live only while the window is open.
