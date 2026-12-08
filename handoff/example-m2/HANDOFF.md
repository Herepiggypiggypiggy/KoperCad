# Handoff: M2 machine examples

Branch `claude/project-thread-fh13ta` (kopercad), one commit on top of #2621's head `c1f52c5` (M1 specs, `example export`). No PR yet: #2621 is not merged and stacked PRs are not allowed; open the PR from main once it has merged, after rebasing on #2592.

Files: `examples/crane-cabinet/`, `examples/crane-simulation/` (spec + `walkthroughs/radio-drive.json`, `golden/`, README), `examples/template-crane/README.md`; `crates/novo-examples/src/{spec,spec_export,build}.rs` and `gallery/kit.rs` (`put_child`), `gates/measure.rs` (optional pins are not open; template parts n/a), `registry.rs` (crane template command); `crates/novo-app/src/app/example/tests/new.rs` (interruption points join nets).

Resume
- `cargo build -p novo-cli`; `target/debug/kopercad-cli example verify crane-simulation --report`.
- To change a spec by script: both specs are plain TOML; `/tmp` helper scripts are gone, edit with tomllib or by hand. Wires split at a junction keep the cable on the two legs that carry cores, the junction leg has none.
- Re-export from the old hand-built code is no longer possible (builders removed); `git show b883a14^:crates/novo-examples/src/gallery/crane.rs` has the old code if needed.

Traps
- Spec element ids (`s98`) are NOT project symbol ids; find a symbol by page, tag and position.
- The exporter writes strip blocks from the width property (n*5.2+4.4), not from terminal counts.
- Without #2592 the cranes are 0.7 K over a device limit in the derived cabinet; with it a fan pair makes 21.6 K margin. Honest limits only: do not raise `max_ambient_c` to pass.
- The heat test `every_example_has_a_heat_result_inside_the_device_limits` and `cabinet_gate` fail until #2592 is in.
- Adding a catalogue part needs cited data; none was invented here.
