# Site plan page and site checks (Factory builder lane S5)

Status: design, no code yet. Plan: `handoff/kits/factory-builder-plan.md` sections 3.2, 5, 13 (decisions 9 and 10).
Depends on S1 (`novo-site` crate, module descriptors and `site::connect`) and S3 (site data model). Both are in
flight; this document fixes what S5 needs from them and what S5 adds.

## 1. Where the user finds it

- File > New > Site opens a project with an empty site plan page. Simulate > Factory builder > Site plan opens it.
- The page appears in the project tree under the site's areas, named `Site plan`.
- Check > Site checks lists the findings (same Issues list and F8 walk as every check). Ctrl+K "site" finds both.
- Without the Factory builder add-on the page still opens and checks still run (core); only the configurator is add-on.

## 2. The site plan page

No change to the public API of `novo-core` (WS-02 stays untouched). A site plan is a page of kind `Overview`
with page property `page.site_plan = 1`. Everything drawn on it comes from site records (S3), not from free
symbols, so one fact lives in one place:

| Object | Source | Drawn as |
| --- | --- | --- |
| Area (control room, MCC room, hall, yard, crane bay) | S3 area | outlined polygon, label with `+LOCATION` |
| Machine instance | S3 instance (x, y, rotation, footprint) | footprint rectangle with attach points |
| Tray, trench, pipe corridor | `site.route.*` records written by S5 | thick polyline with fill percentage |
| Link | S3 link | typed line: power, signal, bus, fluid, product, safety (colour and dash fixed by the type) |
| Crane runway coverage | descriptor `lift-zone` | hatched band |

Units are millimetres on the shared grid and snap. Dragging an instance moves it through a command (undo works);
attach points snap together (product transfer edges, pipe flanges). Live length of each link comes from the routing below.

## 3. Routing between machines (`novo-site::plan`, pure)

Same rules as the cabinet duct router, one level up:

1. Graph: tray and trench polylines are edges, machine attach points and area doors are nodes, snapped to the
   nearest tray node within a tolerance. A link without a tray is routed straight in the area and flagged (SPLAN-05).
2. Shortest path per link (Dijkstra on length), links routed in order of size (largest cross-section first), each
   adding its cross-section to every tray it uses.
3. Cable length = routed length + 2 x slack (default 1.5 m per end, labelled planning value) + vertical rise at each end.
4. Fill per tray = sum cross-sections / usable section. Over the limit (default 40 %, project setting) is SPLAN-06.
5. Separation: power and signal in one tray without a divider is reported through the existing EMC rules (EMC-xx
   findings are reused, not copied).

Results are derived and never stored; the plan stores only geometry and the user's manual route overrides.

## 4. Site checks

A new `ProblemKind::Site` in `novo-checks` (the kind carries the rule id), findings from pure functions in
`novo-site::checks`. Severity as elsewhere: error where the site cannot work or is unsafe, warning where it probably
will not, info where a value is assumed. All safety rows are calculation aids and say so in the finding text.

### 4.1 Plan and wiring

| Id | Severity | Finds |
| --- | --- | --- |
| SPLAN-01 | error | Port pair that `site::connect` rejects (kind, direction, medium, level), with the reason |
| SPLAN-02 | warning | Port with no link where its descriptor says required |
| SPLAN-03 | error | Tag clash across machines (two kits generated one device or wire name) |
| SPLAN-04 | warning | Instances overlapping, or inside another's service clearance, or outside every area |
| SPLAN-05 | warning | Link not routable through a tray or trench |
| SPLAN-06 | warning | Tray or trench over its fill limit |
| SPLAN-07 | warning | Power and signal in one tray without divider (EMC reuse) |
| SPLAN-08 | warning | Aisle narrower than the minimum between two footprints (default 800 mm, planning value) |
| SPLAN-09 | warning | Crane pick or drop point outside every runway coverage band |
| SPLAN-10 | warning | Remote I/O node farther from its machine or the controller than the bus limit of its family |
| SPLAN-11 | info | Supply data missing, typical values used (decision 10: labelled estimate) |

### 4.2 Interlocks and sequence

| Id | Severity | Finds |
| --- | --- | --- |
| SPLAN-21 | error | Cycle in the interlock graph (A permits B permits A) |
| SPLAN-22 | warning | `permit_run` port with no source, or source that cannot be reached by a stop |
| SPLAN-23 | warning | Start order that starts a machine before something it needs (downstream before upstream) |
| SPLAN-24 | warning | Stop in the wrong order (a feeder stopped before what it feeds) |
| SPLAN-25 | warning | Cause-and-effect row without a test, or test without a row |

### 4.3 Site-level safety (decision 9, "very complete")

These use the core safety engines (`novo-safety`, `novo-checks::safety*`, stop category and ISO 13850 rules). They
check consistency across machines; the level of one function stays with the function.

| Id | Severity | Finds |
| --- | --- | --- |
| SPLAN-31 | error | E-stop chain: a machine in a zone has no stop that reaches it, or a chain with no reset |
| SPLAN-32 | warning | E-stop zone boundary unclear: two zones share a machine, or a machine is in no zone |
| SPLAN-33 | error | Stop category matrix: machine A's stop must stop B (category stated) but B's category is lower than required |
| SPLAN-34 | error | Guard door without lock or interlock where the machine's stop time exceeds the access time (ISO 14119 basis, planning) |
| SPLAN-35 | warning | Guard locking: a locked guard with no unlock request path, or unlock allowed while a hazardous run-down is still going (needs stop time from the drive engine) |
| SPLAN-36 | warning | Light curtain or scanner: safe distance (ISO 13855, uses the core safe-distance engine) shorter than stop time times approach speed plus penetration |
| SPLAN-37 | warning | Muting: a muting sensor pair missing, or muting active while both channels are one sensor |
| SPLAN-38 | warning | Safe speed, STO or SS1 across machines: a drive declares STO but no source stops it, or SS1 delay shorter than the ramp |
| SPLAN-39 | warning | Safety function crosses a machine boundary on hard wiring where the two ends have different category or channel count |
| SPLAN-40 | warning | Safety PLC allocation: safety signals on a standard I/O card, or more safety inputs than the safety CPU takes |
| SPLAN-41 | warning | Reset: manual reset missing, reset reachable from inside the hazard zone, or one reset releasing several zones |
| SPLAN-42 | info | Safety function without validation record (links to the validation module) |
| SPLAN-43 | warning | Crane zone: a crane runway over an area another machine occupies without `crane_in_zone` interlock on that machine |
| SPLAN-44 | warning | Fire damper or ventilation permit missing where a process port requires it (kit-declared) |

Every SS finding links to the function and instances it concerns, so the safety documents (decision 9) can list them.

## 5. Honest limits

Planning values (slack, aisle width, fill limit, wall allowances) are labelled and settable. Checks compare what the
model says; they do not read the real plant. Not a certification, not a machinery-directive assessment.

## 6. What S5 needs from S1 and S3

- Instance placement and footprint, area polygons, link records with their port ids (S3 types).
- Port semantic roles and the safety port fields (zone, category, reset kind, guard door) from the module descriptor (S1).
- A hook for `novo-checks::check` to call `novo_site::checks::run(&Project)` without a dependency cycle (novo-site must not depend on novo-checks; findings go out as plain data and `novo-checks` converts them).

## 7. Build order

1. Geometry and routing (`plan`), known cases: straight tray, branch, fill sum, detour around a blocked tray.
2. Checks SPLAN-01..11 and SPLAN-21..05 with one failing and one passing project each.
3. Checks SPLAN-31..44 with hand-calculated cases.
4. Page type in the app: drawing, drag, snap, link display, Check > Site checks list, captures at 1366x768 and 1920x1080.

## 8. Norm basis of the safety checks (project rule)

A check may only use values from norms we hold (`handoff/norms/` summaries or the owner's Normen folder). Held: IEC 60204-1:2018 and -32:2008, ISO 13850, ISO 13849-1 and -2, IEC 62061, ISO 12100, EN 12077-2, EN 15011, ISO 10245-5, and the Control Techniques STO guide (a maker guide, not the norm). **Not held: ISO 13855, ISO 14119, IEC 61800-5-2, ISO 12480-1.** A check on a norm that is not held is built as a structural check with no numeric limit, its finding says "norm not held, limit not checked", and it is listed here for the owner.

| Check | Basis held | Status |
| --- | --- | --- |
| SPLAN-31 E-stop chain | ISO 13850, IEC 60204-1 9.2.3.4.2, 10.7 | buildable |
| SPLAN-32 zones | ISO 13850 (own-words reading) | buildable, structural |
| SPLAN-33 stop category matrix | IEC 60204-1 stop categories 0/1/2 | buildable |
| SPLAN-34 guard without lock or interlock | ISO 14119 | norm not held: structural only (door has no interlock device), no access-time limit |
| SPLAN-35 guard locking and run-down | ISO 14119 | norm not held: placeholder |
| SPLAN-36 light curtain safe distance | ISO 13855 | norm not held: placeholder; core `novo-safety` distance code exists and its source must be confirmed before use |
| SPLAN-37 muting | ISO 13855 / IEC 62046 | norm not held: structural (two sensors, not one) only |
| SPLAN-38 STO, SS1, safe speed | IEC 61800-5-2 | norm not held: structural only; maker guide may back wording |
| SPLAN-39 hard-wired cross-boundary | ISO 13849-1 categories | buildable |
| SPLAN-40 safety PLC allocation | ISO 13849-1, IEC 62061 | buildable |
| SPLAN-41 reset | ISO 13850, IEC 60204-1 | buildable |
| SPLAN-42 validation record | ISO 13849-2 | buildable |
| SPLAN-43 crane zone | EN 12077-2 (held, NL 1998) | buildable, structural |
| SPLAN-44 fire damper permit | none | placeholder, kit-declared only |

Norms to ask the owner for: ISO 13855, ISO 14119, IEC 61800-5-2, ISO 12480-1 (and IEC 62046 for muting).

## 9. Agreements with the data model thread (S3)

- Codes: S3 owns `SITE-xx` and `SAF-xx`; this lane uses `SPLAN-xx` (plan 01-11, interlock 21-25, site safety 31-44, from SS-01..14 in order: old SS-nn is SPLAN-(30+nn)). Findings are mapped to `novo-checks` problems on our side from `model::safety::Finding {code, severity, message}`; where a SAF rule already covers a row it is reused, not duplicated.
- Trays, trenches and pipe corridors live in a second block `plan` under add-on id `novo-site`, with store-style load and edit helpers, not as properties on S3's records.

## 10. Safety catalogue split with S3 (agreed 2026-12-16)

S3's `model::safety::check` (SAF-01..16) and `stop_matrix()` stay the implementation of the structural safety rules. This lane does not re-implement them. Rows of section 4.3 map as: SPLAN-31 = SAF-01/02/04, SPLAN-33 = `stop_matrix()` + SAF-09, SPLAN-35 = SAF-10, SPLAN-37 = SAF-06, SPLAN-39 = SAF-15, SPLAN-40 = SAF-14, SPLAN-41 = SAF-05, SPLAN-42 = SAF-16. This lane implements only the rows that need plan geometry or kit data: SPLAN-32, 34, 36, 38, 43, 44, plus the norm labelling of section 8.
