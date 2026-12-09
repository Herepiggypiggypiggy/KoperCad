# Lesson pipeline lane P7: defect projects

Scope: `defects.toml` per example, the review grader, `kopercad-cli example defects <id>` (docs/learning/PIPELINE.md s9).

Done: planter and grader (`novo-examples/src/defects.rs`), motor-starter and pump-station, six defects each, CLI, tests, docs.
Next, in order: (1) in-app review screen (list findings, grade, reveal) in the Learn window, a P5 programme-layer dependency; (2) a `design-review` lesson kind using the grader; (3) KOP-401 course text; (4) more defect projects (conveyor, plc-cabinet, MCC) with heat and EMC defects the gates can see; (5) tie each defect to a check/gate that should catch it.
Open questions: should the grader accept free-text findings (keywords)? Today it matches by object and kind only.
