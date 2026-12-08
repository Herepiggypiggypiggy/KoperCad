# Roadmap: M1 small examples (motor starter, roller door, pump station)

Goal: each small example is a spec folder in `examples/<id>/`, built by the generic builder, with every
scorecard cell green. Design: `docs/examples/PIPELINE.md`.

- [x] Pump station ported to a spec (`examples/pump-station/`), catalogue parts where one fits, float switch gates the run relays through an interruption point
- [x] Spec extensions the pump needed: `signal` potentials, cable `shields`, interruption points, rungs from an interruption
- [ ] Motor starter: port (needs rotated and custom-pin symbols or a library-symbol redraw), walkthrough exists
- [ ] Roller door: polish to all cells green (cabinet fill and rails come from the right-size lane, entries from E2-E4)
- [ ] Heat: the drives' 60 W planning loss leaves 0.5 K margin; real cooling (fan, vent) is not modelled by the gate yet
- [ ] After #2592 lands: switch the pump to the real 85 W catalogue drive (GEN-VFD-2K2) with derived cooling (fan/vent via `gallery::cooled_scenario`), so the heat cell is green honestly (coordinator, 2026-12-08)
