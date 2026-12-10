# Handoff: lesson pipeline
Resume: `cargo build -p novo-cli`, `target/debug/kopercad-cli lesson queue`, `cargo test -p novo-learn`.
Trap: after improving a lesson run `lesson baseline --update` or the ratchet test keeps the old cells (improvement still passes; a new lesson fails until recorded).
Trap: a retired lesson stays in `catalog.entries` (replay tests in novo-app iterate entries; make them skip Retired when the first lesson is retired).
