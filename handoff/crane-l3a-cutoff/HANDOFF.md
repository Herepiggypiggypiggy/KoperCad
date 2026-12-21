# L3a travel cut-off circuits: handoff
State: done locally, commit not pushed until two privacy screeners clear (see PROVENANCE in the project mount).
What: bridge/crab control pages as per-direction rungs (own temperature-relay contact, breaker aux, interlock per direction); fast request relay per direction; limits pages generated per option combination; status lamps per motion (params status.lamp.bridge/crab/hoist, ready ips DRIVE_READY_BRG_n, CRB_unit_n, HST_unit_n).
Test: cargo test -p novo-tests --test crane_cutoff_matrix every_ (64 combos x 3 bridge drive kinds, ~70 s).
Gaps: hoist status lamp only for frequency-drive hoists (contactor hoists have no ready source yet); crab/bridge power pages are lane P's gate.
Regenerate default-crane: dump texts from the app test the_default_answers_make_the_shipped_default_crane, copy devices/drawing/wiring, set blocks in example.toml; rebuild fixture with scripts/build-crane-kit-addon.sh.
