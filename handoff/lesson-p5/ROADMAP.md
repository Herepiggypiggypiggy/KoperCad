# Lesson pipeline lane P5: programme layer

Scope (docs/learning/PIPELINE.md section 9, P5): `programmes.toml`, lesson kinds `capstone` and `selfcheck`,
progress per course and programme, a local completion record, engine grading of a capstone against gates,
a Programme page in the Learn window with a rail row and a completion badge, Dutch twins for all strings.

Done: see PROGRESS.md.
Next (not P5): Lead/Tin/Aluminium/Koper writing lanes fill the planned courses and replace the two stub
lessons (`lead-capstone`, `lead-selfcheck`, both `status = "draft"`); scorecard columns for programmes
(every course has a capstone or an owner, every lesson Dutch) are a follow-up in `scorecard.rs`.
Open question for the coordinator: the engine change (new check `gate`, `Facts.gates`, grading) is isolated
in `novo-learn` (`grade.rs`, `programme.rs`) and `novo-app` `learn/gates.rs`.
