# Selectivity map and coordination: roadmap
Scope (lane B of research/advanced-power-circuits.md): a map of selectivity over the whole project with the fault current behind each device, cascading versus gap, and a type 1/2 coordination row per motor starter.
Done: engine `novo-checks/src/protection/map.rs`; Protection > Map tab; Issues kind `StarterCoordination`; tests `crates/novo-checks/tests/selectivity_map.rs`.
Next, in order: (1) maker data as a parts-library field (`coordination_type`, `coordination_ka` on contactor/SCPD parts, selectivity and back-up tables as part data instead of the JSON file); (2) maker CSV pair table (`coordination,<scpd>,<contactor>,<1|2>`) read into the starter row; (3) a curves chart with the Ik marker on the picked pair already exists in Curves, add the marker line at the cell's Ik; (4) time selectivity (category B, short-time delay): DONE in the follow-up branch claude/selectivity-time (keys in docs/PROTECTION.md); (5) lesson 1 to 3 of the Advanced concepts track check on `Map`.
Open questions: default need is type 2 (project key `coordination.required_type`); confirm with the owner.

## Follow-up (branch claude/selectivity-pair-data)
Done: part keys `selectivity_pairs`, `backup_pairs`, `coordination_pairs`, `type_designation` (`protection::pairs`, constants also in `novo-parts` `eng`); `MakerTables::from_csv`/`merge`/`coordination`; device names are now type designations (order number of the first part, else tag); the starter claim is the maker's row for the exact protective device and contactor, a contactor listed only with other protective devices gives `NotInTable` (an Issue); window loads `protection-tables.csv` next to the JSON.
Still open: an editor for these keys in the parts library UI (today the generic property editor); voltage in the pair rows; time selectivity (category B); catalogue data for real makers (needs licensed tables, never copied).

## Voltage in pair rows (branch claude/selectivity-voltage)
Done: `@V` on entries and a trailing voltage field in the CSV; `MakerTables::at_voltage`, `tested_below`; Map cell label and hover; starter claim voltage from the exact row. See docs/PROTECTION.md. Still open: parts-library editor; real maker data.

## Editor for the pair keys (branch claude/selectivity-editor)
Done: Inspector rows (Calculation inputs) for `selectivity_pairs`, `backup_pairs`, `coordination_pairs`, `trip_unit` and the electronic settings, validated when typed; the parts-table import maps a column named after a key to that property (test in novo-parts/tests/table_import.rs); scenario 26810. Not done: a dedicated parts-library window editing the keys on the part itself (the import and the device override cover it today).
