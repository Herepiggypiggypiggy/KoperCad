# Lesson pipeline P6: fault lessons

Scope (docs/learning/PIPELINE.md section 9): a lesson can put a fault into the live circuit and wait for the
learner to find and repair it; a `fault-finding` track with five lessons; the three "won't" challenges
re-expressed as faults.

Done
- Lesson format: step `plant`, solve ops `fault` and `repair`, check `fault`, facts `faults`, lint.
- App: injects into the live Defects set (`DefectsLive::plant`, `repair_named`, `fault_names`), planted when a
  step opens (also when it is skipped past), repaired when the lesson ends or restarts.
- Lessons: fault-start-dead, fault-wont-hold, fault-wont-stop (the three challenges as faults),
  fault-welded-contactor, fault-lost-phase. Track and path `fault-finding`. Scorecard baseline updated.
- Tests: novo-learn (format, check, scorecard), novo-app `learn::fault_tests` (planting, symptoms of all five,
  cleanup), replay gate in both modes.

Next (not in this PR)
- Faults that need other kinds of target: PLC output stuck, sensor wiring, drive fault (after the PLC and drive
  examples are in the examples ladder).
- `finished` column: fault lessons have no finished drawing; a "fault report" self-check could replace it (P5).
- Reuse of the safety validation fault injection (PR 2671) once it merges: it injects into safety functions, the
  fault lessons into the live circuit; both use `novo_sim::inject::Defect`.
- Two faults at once (double fault lesson), a hint that names the measurement to make, the Dutch review.
