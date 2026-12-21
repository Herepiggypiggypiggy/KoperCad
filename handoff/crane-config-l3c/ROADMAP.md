# Lane L3c: additions, outlet sizing, selector relay sheets

Part of the crane configurator port (the port plan, lane L3c). Siblings: L3a (travel cut-off grid, thermal stop), L3b (external devices page set, mirrored second crane).

Scope: every option the original offers for additions on an existing control, outlet (socket) sizing and the hoist selection relay sheet, as generic templates and engine code. Nothing copied from the original: formulas are physics, ladders are IEC 60898 preferred ratings.

Done
- Outlet sizing: my own engine was dropped on 2026-12-20 because lane L3b merged an equivalent one (`external_design`, PR 3154). L3c keeps the option-matrix test over it.
- Option matrix test over the real kit `crates/novo-examples/tests/crane_outlets.rs`: 144 outlet combinations, every selector setup, all 511 non-empty subsets of the nine additions.
- Defects the matrix found, fixed in kit data: selection terminals clashed on one function name, tare and reset points dangled, additions on an existing control drew a whole crane, interface points to an existing control counted as missing partners (new partner form `outside:<what>`, `Report::interface`).

Next
- Report page for outlets in the design report (basis per value) with L2 explain pane.
- Per-device sheet numbering and max four devices (L3b owns the page set).
- Screener clearance, then PR.
