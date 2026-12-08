# Roadmap: M2 machine examples

Scope (docs/examples/PIPELINE.md, track M2): crane cabinet, crane simulation, crane template as spec-built, gate-checked examples.

Done
- Spec carries what the crane needs: further-function symbols with pin names (receiver blocks), project properties, add-on blocks (radio and bindings), device text and flag properties; the exporter writes them (round trip tested for both cranes).
- `examples/crane-cabinet/` and `examples/crane-simulation/` built from spec folders; `gallery/crane.rs` and `crane_sim.rs` are wrappers.
- Junctions for the five wire overlaps; wiring, sim (walkthrough `radio-drive.json`), golden, outputs and docs gates done.
- Crane cabinet now draws the simulation's receiver control (the old single relay A1 closed hoist up and down at once).
- Crane template: README, command `file.new_crane`, parts gate n/a for templates.

Next, in order
1. Rebase on #2621 (M1 specs) and #2592 (fit engine, fan pair); heat and cabinet cells depend on it (trial merge: heat margin 21.6 K).
2. `kopercad-cli example baseline --update`, full app tests, clippy, QA evidence at the exact head.
3. Real catalogue parts for the 48 V AC contactors, pole-changing motor, brake rectifier, radio blocks, drives (starter catalogue has none; needs cited maker data, a parts-lane task).
4. Cogs in the crane: phase monitoring relay DONE (#2626 made walkthroughs run cogs; cog files are embedded as `cog:<file>` project properties in example.toml, device property `sim.cog`). Still to do: two-channel safety relay (iec/safety/relay + emergency_stop_2ch, monitored start) for the emergency-stop chain.
5. Crane template as a spec route or numbered, warning-free pages (20 warnings, 39 open pins by design).

Open questions: whether the template should carry parts at all (set to n/a for now).
