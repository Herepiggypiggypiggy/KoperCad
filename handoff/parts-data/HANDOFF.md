# parts-data: handoff
Branch claude/project-thread-jvbm2n. PR: rating checks v2 (see PROGRESS.md for head).
What changed: `novo-parts/src/rating.rs::sizing` now combines current, voltage rating (Mcb, Mpcb, FuseHolder, Contactor, Disconnector; device keys voltage_v / rated_voltage_v) and breaking capacity (Mcb, Mpcb; device key ik_ka; part keys breaking_capacity_ka, breaking_ka, icu_ka, icn_ka, ics_ka). A failing check rules the part out; a part silent where the device states a value is "not checked" and never Certain nor auto-assigned. Devices that state no voltage or ik_ka are unaffected.
Audit: tests/catalog_ratings.rs fails when a built-in sized part has no rating, no readable voltage, or a breaker has no breaking capacity.
Trap: starter.json values added (690 V, 100 kA, 32 A fuse holder) are from memory of maker data and marked "estimated" in sources; verify with datasheets. Do not add numeric `rated_voltage_v` to parts: `sized_for` would then require equality with the device's voltage_v.
Resume: CARGO_TARGET_DIR=/tmp/kc-target cargo test -p novo-parts.
