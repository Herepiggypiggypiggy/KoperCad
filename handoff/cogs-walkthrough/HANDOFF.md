# Cogs in walkthroughs: handoff

Branch `claude/project-thread-pztzc0` in kopercad, one PR from main. Engine change in
`crates/novo-sim/src/walkthrough.rs` (`Side::settle`, `bind_cogs`), `machine.rs` (`Machinery.cogs`) and
`cog/embedded.rs` (embedded-copy helpers moved here from the app). App glue: `app/cogs/mod.rs`
(`resolve`, `walkthrough_cogs`) and `app/defects_card/mod.rs`.

Behaviour: with a cog on the drawing, each step settles through `CogBench::run` (dt = time step), then up to 8
zero-time rescans so chains of cogs catch up; a plant with cogs always steps at 0.05 s because a cog's own timers
are invisible to `Settled.timing`.

Trust: headless `walkthrough::run` runs the project's embedded copies (sandboxed interpreter). The app asks
the live-view rule (allowed, or equal to the cogs folder copy).

Resume: `cargo test -p novo-sim --test cog_walkthrough`; QA evidence in qa/pr<N>-<sha8>/ on the mount.
Trap: the safety relay model needs S11/S21 fed (the sample reads loops), see the test plant.
