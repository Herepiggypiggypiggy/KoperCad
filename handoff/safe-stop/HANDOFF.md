# Handoff: safe stop
Branch claude/project-thread-m0cnkg (kopercad). Engine: crates/novo-safety/src/{distance,interlock,safestop}.rs, UI: crates/novo-app/src/app/safety/stopping.rs (inputs are not yet stored in the project).
Resume: `cargo test -p novo-safety`; `cargo test -p novo-app --lib safety`; run scripts/fmt.sh. Coordinate with the safety-circuit patterns thread. Own words only, no norm text.
