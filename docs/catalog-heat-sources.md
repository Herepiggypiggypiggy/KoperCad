# Catalogue heat limits: where the numbers come from

Every catalogue part that mounts on a DIN rail or a plate and gives off heat states the highest ambient
temperature it takes (`data.max_ambient_c`), so the heat result (cabinet gate, Heat panel) can judge it:
a part with a loss and no limit never fails. `crates/novo-parts/tests/it/heat_data.rs` checks this for
the catalogue, and `crates/novo-examples/tests/heat_limits.rs` checks that every device with a loss in
the roller door and the pump station has a limit.

## Honest status

All 148 limits in the three catalogue files are **estimates** (`sources.max_ambient_c = "estimated"`),
and the product shows the "(estimate)" tag on the result they feed. The maker datasheets were not
reachable when the values were written (the maker sites are not on this build environment's network
allowlist), so no value was read from a datasheet. Where a part is recorded as `maker_datasheet` for
another figure, that figure is unchanged; only the ambient limit is an estimate.

To turn an estimate into a datasheet value: open the maker's datasheet, copy the "ambient temperature,
operation" upper limit, change the number, set the source to `maker_datasheet` and add the datasheet's
document number to the part's `provenance`.

## The values, by kind of part

| Kind | Limit | Reasoning |
| --- | --- | --- |
| Contactors, motor protection breakers, overload relays, auxiliary relays (Siemens SIRIUS 3RT, 3RV, 3RU, 3RH; Schneider LC1D, GV2, LRD) | 60 C | Typical rating of the families without derating; datasheets of these families commonly state 60 C or more |
| Miniature circuit breakers, fuse holders (Siemens 5SY, 3NW) | 55 C | Typical MCB reference is 30 C with derating up to 55 to 60 C; 55 C is the conservative end |
| Pushbuttons, pilot lamps (Siemens 3SU1, Schneider XB5, generic 22 mm) | 60 C | Front-panel devices, typical 60 to 70 C |
| Terminal blocks (Phoenix UT 2,5 family) and strips built from them | 60 C | Conservative; the block itself is rated far higher, the limit protects the conductors |
| Power supply (Phoenix 2904601, generic 24 V supplies) | 60 C | Typical full-load rating before derating |
| Frequency drives (generic GEN-VFD-*) | 50 C | Typical for IP20 drives at full load; above 40 C most makers derate |
| PLC CPU and cards, Ethernet switches | 55 C | Typical for modular controllers |
| Manual motor starters (generic GEN-MS-*) | 60 C | As the Siemens breakers above |
| Control transformers, bonding bar, fuse block (library gaps) | 40 C, 70 C, 55 C | Control transformers are usually rated for 40 C, the copper bar is not heat-limited, fuse blocks as fuse holders |
| Fans | 55 C | Typical bearing and winding rating of axial filter fans |
| Enclosures | 35 C | The usual outdoor-free reference for sheet steel enclosure heat calculation |
| Solar chargers, inverters, UPS, other library-gap equipment | 40 to 45 C | Typical full-power rating of this equipment |

The exact per-part value is in the catalogue data itself (`crates/novo-parts/catalog/*.json`).
