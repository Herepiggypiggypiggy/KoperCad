# Machine view handoff
Window: Simulate > Machine view (command id still `sim.hoist3d`; code in `app/hoist_3d.rs` and `app/machine_view.rs`). The crane stays the default; the Machine list picks a declared scene.
Engine: `crates/novo-view3d/src/machine.rs` (TOML via serde, `check`, `build(values) -> Scene`), shipped scenes in `crates/novo-view3d/scenes/`.
Signals: `manual` (slider) or `travel` (position of a Drive run travel axis picked in the window). Boxes only; picture, not measurement.
Rename touched ~30 QA scenarios (text "Hoist in 3D" is now "Machine view"). New scenario 27161.
Not persisted yet: the machine choice and axis picks are not saved in the project.
