# Handoff: crane sizing engines
- Code: `crates/novo-drive/src/sizing/` (`class_tables`, `rope_wheel`, `travel`, `brake_stop`); no new crate.
- Honesty: class limits, group matrix, rope safety factor, drum ratio, dynamic factor and holding factor are tagged `TableStatus::Unverified`; they are plain data a caller can replace. No norm text is in the repo.
- Every function has a hand-calculation test (arithmetic in the test comments).
- Models stated in docs: brake delay at constant speed, rolling resistance from lever arm and bearing friction, quasi-static swing limit.
- No UI entry yet by design: the wizard generators `size.hoist` and `size.travel` (K11) and the Duty class check (K12) call these.
