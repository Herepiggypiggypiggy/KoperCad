# Handoff, KOP-401
Branch claude/project-thread-21torl. Lessons written with a generator (not committed); edit the lesson.toml files directly now.
Facts: the Design review window has no UI anchors, so its steps are `manual`; grading steps use `review` checks (score = found percent less 10 per false). Defect projects: motor-starter, pump-station, conveyor-line, ventilation-unit only.
Standards rule (Tadjiro 12-15): anything that should come from a norm must come from a norm we hold (handoff/norms/); otherwise leave it out. KOP-401 quotes no norm; tag letters are described as this project's rule.
Traps: reading steps cannot have solve or pause; the track list is asserted in crates/novo-learn/tests/repo_lessons.rs.
