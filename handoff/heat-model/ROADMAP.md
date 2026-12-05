# Heat model objects: roadmap

Scope: readiness plan T8 step 1 (the WS-02 request): heat data moves from JSON text properties into novo-core.

Done (this PR):
- `novo_core::HeatSetup` on `Structure.heat`: openings, door seal, fans inside, shell. Command `SetHeatSetup`, `Tx::set_heat_setup`.
- Storage schema v4 moves the old `heat.openings`, `heat.inside_fans` and `heat.shell` properties into it. Unreadable text stays.
- Heat panel stores read and write the object (`app/heat/model_bridge.rs`).

Next, in order (T8 UI work, not this PR):
1. Panel types (`VentSpec`, `InsideFan`, `ShellSetup`) become the novo-core types, drop the text change tokens and `sync_*_now`.
2. Remove the Vents panel's private undo; edits go through `Command::SetHeatSetup` per gesture.
3. Shared simulation panel (Setup/Run/Result/Display).
4. Also move `heat.scale` (display) and `heat.wire_current_factor` if they should be model data; left as properties on purpose.
5. Revision snapshots still hold the old properties; `Structure::heat_setup()` reads them, a revision diff of heat does not exist yet.
