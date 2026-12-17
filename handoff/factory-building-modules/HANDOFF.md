# Factory builder D6: building board machine modules

State 2026-12-17: five descriptors in `addons/building-kit/pack/data/modules/` (board-1ph, board-3ph, subboard, meter-cabinet,
lighting-power), pack header `addons/building-kit/pack/manifest.toml` (API 3), build script
`scripts/build-building-kit-addon.sh` (writes one `machine-module` contribution per file), tests
`crates/novo-site/tests/building_kit.rs`.

Rules used: every port is `estimate` with a source line; NEN 1010:2020+C1:2024 appears only as own-words summary readings
(411.3.2.2 table 41.1 times, 411.3.2.3/.4 distribution times, 411.3.3 30 mA on sockets, 411.3.4 luminaire circuits). No safety
port: emergency switching and fire-alarm rules (NEN 1010 465) are not read. NEN 3140, IEC 60898-1, 61008, 61009 are not held.

Open (not done here):
- No site UI exists yet on main (S5 site plan page, PR 2977), so there is no screen and no QA scenario for these modules.
- Stand-in: descriptors have no `stand_in`; a pass-through feeder stand-in (power out follows power in, trip contact) is a core
  request for the S4 stand-in lane (PR 2979). Descriptors then add `stand_in = "core.feeder"`.
- CI job `Building kit add-on` and `scripts/gates/building-kit.sh` added (no QA fixture package yet; add the comparison with the first scenario).
- Catalogue index row in kopercad-addons and the QA fixture package are not added.
- Later modules: EV/PV connection (needs RCD type model C1), heat pump feeder.
