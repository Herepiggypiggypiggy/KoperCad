# Handoff: M3 plant examples

Branch `claude/m3-plants` (main + the M1 spec branch's four commits, merged with `-X theirs`; M1 has no PR yet).
If M1 merges first, rebase and the M1 content drops out of this diff.

Resume: `export CARGO_TARGET_DIR=...; cargo build -p novo-cli; kopercad-cli example verify <id> --report`.
Specs are embedded with `include_str!` (`spec.rs`, `embedded`): rebuild the CLI after editing TOML.

- `examples/<id>/{example,devices,drawing,wiring,cabinet}.toml`, `walkthroughs/`, `plc/program.st`, `golden/`, `README.md`.
- PLC cards: `crates/novo-examples/src/gallery/plc.rs` (`card_part`, `place_card_channel`); builder in `build.rs`.
- Update goldens only in a PR meant to change them: `kopercad-cli example update-golden <id>`, then `example baseline --update`.

Traps
- A feed is a source. A net gated by a device (a sensor output into a relay) is an interruption point.
- Walkthroughs cannot check PLC-driven coils (see roadmap). Breaker aux contacts need `hold` in the PLC test rig to read "ok".
- Exported element ids (`s123`) are labels, not symbol ids.
