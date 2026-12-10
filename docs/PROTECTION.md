# Protection and cable engineering

The calculation core behind the Issues list rows *Cable rating*, *Voltage drop*, *Breaking capacity*,
*Disconnection time*, *Thermal withstand*, *Motor starter* and *Protective conductor*, plus the engines
a designer reaches from the command line today and from the Checks workspace next. All of it is pure
Rust in `crates/novo-checks/src/calc/` (no model, no I/O), so the app, `kopercad-cli` and Python share it.

## What is model, what is exact

Every result is a *planning value* until the tables behind it are checked against the standard in force.
The engine never hides that: each report prints the table version and says how many columns are unverified.

| Part | Status | What the user's licensed copy changes |
| --- | --- | --- |
| Ampacity tables (`calc::tables`) | Built-in values for copper PVC/XLPE, 1.5 to 120 mm², methods B1, B2, C. **Unverified**: entered without the standard; public secondary sources agree on most cells but disagree on column labels in others, so none is claimed as checked. XLPE method B2 with three loaded conductors is **absent** (returns "no value", never a guess) | Load IEC 60364-5-52 Tables B.52.2 to B.52.5 (ampacity), B.52.14 (ambient) and B.52.17 (grouping) as CSV; those columns become *Licensed* |
| Ik network (`calc::network`) | **Formulas follow IEC 60909-0** (c factors, KT, kappa ratio method, symmetrical components, motor contribution rule). Checked against a phase-domain solve and hand calculations in the tests; no published IEC 60909-4 worked example is reproduced yet | Nothing to load; check c_max (1.05 vs 1.10) for your supply tolerance |
| Time-current bands (`calc::curves`) | **IEC 60898-1** test points (1.13, 1.45, 2.55 In; 3-5, 5-10, 10-20 In), **IEC 60947-4-1** relay classes, **IEC 60269-1** conventional fuse currents. Between the points: straight lines on log-log axes. gG melting times and electronic trip tolerances are *not* in the standards: they are assumptions and are listed in the report | Maker curves (`Characteristic::Points`) replace the generic bands |
| Selectivity and back-up (`calc::selectivity`) | Generic bands are a conservative envelope (can only say "selective" when the standards guarantee it). **Back-up can only come from a maker table** | Load the maker's selectivity/back-up and coordination tables as CSV |
| SCCR (`calc::sccr`) | UL 508A SB procedure as understood; **default component ratings (SB4.1) are unverified planning values**. Limiter credit needs the maker's let-through data and gets none without it. IEC 61439 route uses IEC 60947-1 Table 16 peak factors | Load SB4.1 defaults; load limiter let-through |
| Selectivity map and starter coordination (`protection::map`) | The map runs the same generic-band analysis as the Selectivity tab for every pair on a chain, up to the fault current at the downstream device; a pair is only maker-proven when a table row decides it, everything else says "(estimate)". Cascading (back-up covered) is told apart from a gap. The starter row compares the maker's `coordination_type` / `coordination_ka` with the type the project needs (`coordination.required_type`, default 2); nothing stated gives "No maker data", never a pass | Maker selectivity, back-up and coordination data per part |
| Starter sizing (`calc::starter`) | Rules of thumb are marked as such (fuse factors 1.6/2.0/2.5, magnetic trip ≥ 12 Ie); motor current estimated from typical IE3 values only when the nameplate is missing, and the report says so | Maker catalogs and coordination tables |

Nothing in this crate certifies a design. It assists; the engineer certifies.

## Where the user finds it

| Part | Entry point |
| --- | --- |
| Circuit report (Ib ≤ In ≤ Iz, drop, Icu, k²S², minimum short circuit, disconnection, PE, selectivity) for a supply described in JSON | `kopercad-cli calc plant.json [--tables licensed.csv] [--pairs maker.csv] [--json]`; example in `docs/examples/protection-sample.json`; exit code 1 when a circuit fails |
| Cable rating, breaking capacity (now from a transformer), disconnection, thermal withstand on the drawn project | Issues list (design checks panel): kind *Cable rating* etc., waivable; inputs are properties, see the table in `crates/novo-checks/src/calc_checks.rs` |
| Starter sizing, SCCR | Engine and tests today. The Checks workspace "Calculations" tab and the Ctrl+K command "Size this circuit" are the UI follow-up (needs the UI integration thread; the engine call is `calc::starter::size_starter`) |

## Property keys added in this lane

`install_method` (B1, B2, C), `ambient_c`, `grouped_circuits` on a wire or cable;
`supply.transformer_kva`, `supply.uk_percent`, `supply.transformer_pk_w`, `supply.min_short_circuit_ka`,
`supply.network_sk_mva_max`, `supply.network_sk_mva_min` on the project. Without `install_method` the cable
rating check says nothing: the rating depends on it and a default would be a guess.

## Data the parts library must provide

Sent to the Parts library thread: rated current, Icu/Ics, trip curve and magnetic band, adjustable Ir/Isd/Ii,
let-through I²t over prospective current, SCCR, gG class, contactor AC-3/AC-1 and largest SCPD (type 1 and 2),
relay range and class, motor data, cable r20/x/max temperature, terminal and busbar ratings, transformer data.
Each with a source tag; unknown stays unknown.

## CSV formats

- Ampacity tables: `ampacity,<PVC|XLPE>,<B1|B2|C>,<2|3>,<mm²>,<A>`; `ambient,<PVC|XLPE>,<°C>,<k>`; `grouping,<n>,<k>`.
- Pair tables: `selective,<up>,<down>,<kA|total>`; `backup,<up>,<down>,<kA>`; `coordination,<scpd>,<contactor>,<1|2>`.
- SCCR defaults: `<kind>,<kA>`.

## Maker pair data on the parts and in files

A maker prints selectivity and back-up per downstream breaker against upstream breakers, and coordination per
protective device and contactor. KoperCAD keeps that data where the type lives, on the parts, and matches by the
device's type designation (`type_designation`, else the order number of its first part, else the tag):

| Key | On | Example |
| --- | --- | --- |
| `selectivity_pairs` | downstream device or part | `NSX100=T; NG125=6.0` (upstream type = kA, or `T` total) |
| `backup_pairs` | downstream device or part | `NSX100=25` |
| `coordination_pairs` | contactor or starter | `3RV2021=2@50; NSX100=1` (protective device = type `@` tested kA) |

A bad entry is shown in the Protection window ("Not read: ...") and never guessed; the good entries next to it are kept.
The Map tab and the starter rows use the parts' data first, then the person's files in the KoperCAD folder under
`%APPDATA%`: `protection-tables.json` and `protection-tables.csv` (lines `selective,<up>,<down>,<kA|T>`,
`backup,<up>,<down>,<kA|T>`, `coordination,<scpd>,<contactor>,<1|2>[,<kA>]`; the first bad line is named). The Issues
list (Starter coordination) reads the parts only, because a file next to the program travels with nobody.
A contactor the table lists, but not with this protective device, is **not coordinated** as far as the maker says.

## Selectivity by time delay (electronic trip units)

A breaker symbol (`mcb_*`) becomes a breaker with an electronic trip unit when the device or its part states `trip_unit` = `electronic` (or `lsi`), or any of `tr_s`, `isd`, `tsd_s`, `ii`. Keys, all on the device or its first part: `setting_a` (Ir), `tr_s` (long-time delay at 6 Ir, default 12 s), `isd` (short-time pickup, multiple of Ir; absent means no short-time zone), `tsd_s` (short-time delay, default 0.1 s when `isd` is set), `i2t_ramp`, `ii` (instantaneous pickup, multiple of Ir; absent means off), `opening_s` (default 0.02 s), `icw_ka` (short-time withstand). The band uses typical tolerances (long-time 0.8 to 1.2 tr, pickups 0.9 to 1.1) and says so under "assumed"; the maker's curve replaces it.

With a short-time delay the upstream unit waits `tsd_s` above the pickup, so a pair is selective by time up to `icw_ka`; above it the delay cannot be relied on and the pair is not selective. The Map cell then reads "by time delay (estimate)" and its hover names the withstand. Without `icw_ka` the delay is trusted at every current and the missing value is listed, never invented.

## The voltage a table was tested at

A maker prints one selectivity or back-up table per voltage (230/240, 400/415, 440, 690 V). Every entry may end in `@` and its voltage: `NSX100=6@400V; NSX100=4@690V` on a part, `selective,NSX100,iC60N C16,6,400V` in the CSV, `3RV2021=2@50kA@400V` or `coordination,3RV2021,3RT2025,2,50,400V` for a starter (kA first, a number ending in `V` is the voltage). The analysis uses the row tested at the lowest voltage that is not below the feeder's (a 440 V table holds on a 400 V circuit, not the other way round), else a row that states no voltage. A pair whose tables are all tested lower is treated as having no table: the cell is an estimate and says "table below this voltage" (the hover gives both voltages). For a starter the exact row keeps its low voltage, so the row reads "Tested at lower voltage". The feeder voltage is the project's supply voltage (`Study::voltage_v`).

## Typing and importing the pair keys

- **On one device**: select it, open Calculation inputs in the Inspector. A protective device has *Selectivity table* and *Back-up table* (`NSX100=6; NG125=T`: upstream type, kA or T, each optionally `@400V`), a contactor or starter has *Starter coordination* (`3RV2021=2@50`: protective device, type 1 or 2, optional tested kA). A bad entry is refused with the reason, an empty field clears it. What the part carries is shown too; typing overrides it on this device.
- **An electronic trip unit**: type `electronic` in *Trip unit* and the settings rows appear (Ir, tr, Isd, tsd, Ii, Icw), see "Selectivity by time delay".
- **For a whole library**: File > Import > Import parts table: name a column `selectivity_pairs`, `backup_pairs` or `coordination_pairs`; the mapping step offers it as "Other data" under that key and the text is kept on each part exactly as written. A maker's own PDF table has to be turned into that column (or into `protection-tables.csv`) by the person: nothing is copied from a maker.
