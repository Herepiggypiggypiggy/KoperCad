# Cogs in walkthroughs: roadmap

Scope: `novo_sim::walkthrough` evaluates cogs (device behaviour models) exactly like the live view, so example
circuits gated by a cog (phase monitor, E-stop safety relay) pass the simulation gate and a walkthrough JSON can
state what they do.

Done
- Both plants (healthy and defect side) each run their own `CogBench`; plain runs, hoist/winch ticks and defect
  injection all settle through it.
- `Machinery.cogs` lookup; default is the project's own embedded copies (`cog:<file>` properties).
- App: Defects card walkthrough runs use the live view's trust rule (allowed or identical to the cogs folder).
- Tests: `crates/novo-sim/tests/cog_walkthrough.rs` (phase monitor with lost phase, safety relay start and
  E-stop, missing cog fails, lookup finds a cog the project lacks).

Next
- M2 machines thread (handoff/example-m2) uses cogs in the crane examples.
- A cog-timed run of 3600 s steps at 0.05 s on both plants; measure if an example needs it.
