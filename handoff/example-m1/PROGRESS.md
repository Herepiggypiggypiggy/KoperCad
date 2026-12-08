# Progress: M1 small examples

- 2026-12-08: pump station ported to `examples/pump-station/`: 104 wires, 0 overlaps, G-sim done (14 checks), README, goldens, QA scenario 26151, baseline raised (wiring, sim, golden, outputs, docs).
- 2026-12-08: `kopercad-cli example export <id> --dir examples` writes any registered example as spec files (`novo_examples::spec_export`); round trip tested on motor-starter, pump-station, roller-door, conveyor-line (same pages, devices, wires, cables, terminals, symbols). Rungs come out as plain elements. M2-M4 threads can start from it.
- Motor starter: the shipped example can be exported and built from a spec, but `build_example` stays as the engine fixture (many app tests depend on its exact layout) and the safety function (ISO 13849 demo in the project info) has no spec section yet.
