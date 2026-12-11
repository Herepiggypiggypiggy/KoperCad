2026-12-10 12:20 UTC design doc written, draft PR opened

## 2026-12-11 (K1 reader lane)
- K1a #2774 (novo-examples external.rs loader), K1b #2787 (Ctrl+K rows), K1c #2806 (Start centre cards), K1d #2807 (Simulate > Cogs > Add from add-ons) merged. Fixtures: qa/fixtures/addons/src/kit-example, kit-cogs; scenarios 27800/27800b, 27810/27810b.
- K6 packaging exists (addons/crane-kit, scripts/build-crane-kit-addon.sh, scripts/gates/crane-kit.sh).
- K8: the phase monitor relay and 2-channel safety relay cogs are copied into addons/crane-kit/pack/data/cogs (core keeps its own copies until K10 deletes them; the copy is deliberate so the kit works before that). Test: crates/novo-tests/tests/crane_kit_cogs.rs.
- Traps: state.rs forces the full selective gate; background qa-gate dies when the turn ends, run chunks in the foreground (timeout under 600 s) and merge results.json with prefixed finding ids; the mount lags (rewrite evidence files, copy into head/); the cloud disk fills (delete target/debug/incremental).
