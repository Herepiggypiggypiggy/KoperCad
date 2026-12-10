# Handoff: M2 machine examples

Branch `claude/project-thread-fh13ta` (kopercad), rebased on main (#2621 and #2592 merged); PR opened from this branch.

Files: `examples/crane-cabinet/`, `examples/crane-simulation/` (spec + `walkthroughs/radio-drive.json`, `golden/`, README), `examples/template-crane/README.md`; `crates/novo-examples/src/{spec,spec_export,build}.rs` and `gallery/kit.rs` (`put_child`), `gates/measure.rs` (optional pins are not open; template parts n/a), `registry.rs` (crane template command); `crates/novo-app/src/app/example/tests/new.rs` (interruption points join nets).

Resume
- `cargo build -p novo-cli`; `target/debug/kopercad-cli example verify crane-simulation --report`.
- To change a spec by script: both specs are plain TOML; `/tmp` helper scripts are gone, edit with tomllib or by hand. Wires split at a junction keep the cable on the two legs that carry cores, the junction leg has none.
- Re-export from the old hand-built code is no longer possible (builders removed); `git show b883a14^:crates/novo-examples/src/gallery/crane.rs` has the old code if needed.

Traps
- Spec element ids (`s98`) are NOT project symbol ids; find a symbol by page, tag and position.
- The exporter writes strip blocks from the width property (n*5.2+4.4), not from terminal counts.
- Without #2592 the cranes are 0.7 K over a device limit in the derived cabinet; with it a fan pair makes 21.6 K margin. Honest limits only: do not raise `max_ambient_c` to pass.
- Heat and cabinet gate pass since #2592. The crane cabinet lands in the 600 x 1800 stock floor box (rows of the relays and drives need the height) with a fan pair.
- Live tests (`crane_sim.rs`) press the reset button -S1 and allow the example cogs (`allow_pending_for_test`).
- Adding a catalogue part needs cited data; none was invented. Six crane articles now are real Siemens catalogue parts (`catalog = [...]` in both specs): 3RT2016-1AH02 (9 A, also the 2-pole brake contactor), 3RT2018-1AH02 (16 A), 3RT2026-1AH00 (25 A), 3RV2011-1GA10 (4.5-6.3 A), 3RV2011-1KA10 (9-12.5 A; the old planning range 9-14 A does not exist at Siemens). Sources: `docs/parts/crane-sources.md`.
- Follow-up: phase monitor is Siemens 3UG4513-1BR20, safety relay is Pilz PNOZ X3P 777313. Still generic planning articles (no maker data): pole-changing motor, brake rectifier, radio receiver and output module, VFD, 2-pole MCB, 48 V AC lamp, control transformer, interposing relay, switch-disconnector, limit switch, e-stop, reset button, cables, brake. Siemens sites (siemens.com, sieportal, support.industry) were not reachable from the cloud; datasheets came via Mouser, RS and Mercateo copies of Siemens data sheets.
