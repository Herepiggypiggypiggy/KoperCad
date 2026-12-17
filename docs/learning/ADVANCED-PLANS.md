# Lesson plans for tracks L11 to L14

Merged 2026-12-09 from the research notes `handoff/research/safety-design-methods.md`,
`safety-circuit-patterns.md`, `advanced-control-circuits.md` and `advanced-power-circuits.md` (private
project files, not in the repository). The feature map behind the tracks is `ADVANCED-MAP.md`; the
rules for building a lesson are `PIPELINE.md`.

"Ships today" means the lesson can be written and replayed on the current engine. "Waits" names the
build lane it needs; the track thread writes those lessons last, with `status = "draft"`, and flips them
when the lane merges (a lesson must never teach a control or a result the app does not have). Every
lesson says honestly where the app gives an estimate, and none quotes norm text.

Every lesson here is new: none replaces an existing one, except that safety-circuit and
safety-functions are rewritten into L11 and retired with `lesson retire`.

## L11 Safety design (about 12 lessons, 10 to 20 minutes each)

Audience: a designer who knows the schematic basics. Each lesson ends with the safety function sheet
filled in further. Base examples: motor starter (M1), conveyor-line and filling-line (M3), crane.

| # | Lesson | Example | Ships today? |
| --- | --- | --- | --- |
| 1 | What a safety function is: hazard, sensor, logic, actuator; read an existing e-stop circuit; open Check > Safety functions | crane | Ships today |
| 2 | Risk assessment in 15 minutes: S/F/P to required level; the required-level graph | conveyor-line (pinch point) | Ships today (graph); the full risk module waits on G-risk |
| 3 | Stop categories and the e-stop circuit: cat 0 vs 1, reset that does not restart, station per position | motor starter | Ships today |
| 4 | Doing the PL calculation: B10d, operations per year, MTTFd, DC, CCF, category; achieved vs required; "estimate, not a certification" | filling-line door | Ships today (novo-safety) |
| 5 | The SIL route: subsystems, lambda_d, beta, PFH; same function on both routes | filling-line door | Ships today |
| 6 | Why two channels: break a wire in the simulation, see one channel fail and two channels detect | motor starter | Waits: library batch 1 and Cogs relay models (D) |
| 7 | Reset done right and the feedback loop: weld a contactor, the reset refuses | motor starter | Waits: fault injection F1 and relay models (D) |
| 8 | Guards and guard locking: coding, series connection and its DC trap, defeat | filling-line, two doors | Waits: library batches 1 and 2 (A, E) |
| 9 | Light curtains and the stop-time distance question | conveyor-line | Waits: stopping-time estimator (G5) |
| 10 | Drives and safe stop: STO, SS1, brake, measured stop time | crane with Cogs drive | Waits: G5 and G7 |
| 11 | Validate it: test plan per function, inject faults, record results | crane | Waits: G8 |
| 12 | Document it: safety function sheet, calculation sheet, fault exclusions, test list, instructions for use | any | Partly today (`export.safety_sheets`); the full pack waits on G9 and the link from drawing to function (B) |
| Capstone | Make this machine safe: three hazards, build the functions, pass every check, export the pack | motor-control-centre or conveyor | Waits: B and G8 |

Build lanes named in the research: B safety function link (drawing to function blocks, B10d and DC
autofill), A and E circuit library batches, C safety wiring checks, D safety simulation on Cogs, F1 fault
injection, G5 stopping time, G7 drive safe stop, G8 validation record, G9 documentation pack.

## L12 Power and protection (13 lessons, about 15 minutes each)

Base: pump-station, or a conveyor with a drive; one machine the learner already knows. Prerequisites: L2
Circuits and L3 Terminals and cables. Already built in the app and worth teaching first: Calculations,
per-device short-circuit current, selectivity curves, transformers, busbars, 61439 assembly (see
`ADVANCED-MAP.md`), so the first lessons below can be written without waiting.

| # | Lesson | Example | Ships today? |
| --- | --- | --- | --- |
| 1 | Why breakers trip together: selectivity by current, time and energy; the selectivity view on the pump feeder | pump-station | Ships today (`view.protection`) |
| 2 | Cascading, and when it costs you selectivity (swap the downstream breaker) | pump-station | Ships today |
| 3 | Size a cable and check the drop and the short-circuit withstand | pump-station | Ships today (Calculations); added to the research list |
| 4 | Short-circuit current at every device, earth fault | motor-control-centre | Ships today (per-device Ik); added |
| 5 | Supply transformer: tap, vector group, inrush, regulation | motor-control-centre | Ships today; added |
| 6 | Busbars in the cabinet: impedance, 3D, collisions | motor-control-centre | Ships today; added |
| 7 | Assembly record (IEC 61439): heat, insulation, short-circuit rating | motor-control-centre | Ships today; added |
| 8 | Type 1 vs type 2 coordination at the pump starter's Ik | pump-station | Verify against the engine before writing |
| 9 | Starting methods compared: direct, star-delta, soft, drive; the voltage dip row | pump-station | Waits: research build threads A and E |
| 10 | Drive with bypass: build it and find the planted interlock error | pump-station | Verify; needs the bypass macro |
| 11 | Braking resistor for the hoist stop; shared DC bus | crane | Verify; needs the crane drive models |
| 12 | Harmonics and a line reactor; power factor and detuning | motor-control-centre | Waits: research thread D (estimates) |
| 13 | Earthing systems TN, TT, IT with insulation monitoring; RCD and drive leakage | pump-station | Waits: research thread F |
| 14 | Redundant 24 V and UPS; kill one in the simulation | any | Verify |
| 15 | Generator supply: dip and fault current | any | Verify; waits on supply model |
| 16 | Energy metering: CT ratio, burden, the open-secondary mistake | any | Waits on an engine step |

Lessons 3 to 7 are the same features the owner's threads built in the last days; they come first because
nothing teaches them yet. Lessons 8 to 16 are written last, and each says when a step is a plan.

## L14 Advanced control (13 lessons)

Each lesson builds a small drawing, breaks it, and shows the result in the live view. Base: crane
simulation, conveyor-line, filling-line.

| # | Lesson | Ships today? |
| --- | --- | --- |
| A1 | Seal-in and stop: build it, cut power, see it drop; swap in a welded auxiliary fault | Ships today |
| A2 | Forward/reverse: remove the interlock, inject both coils, see the short; add electrical, then mechanical interlock | Ships today |
| A3 | Sequencing: three conveyors starting in order, stopping in reverse, with feedback proving | Ships today |
| A4 | Permit chains: hoist limits and brake release; find which permit blocks the raise | Ships today |
| A5 | 24 V budget: size a PSU, add loads until the check warns, swap an MCB for an electronic module | Waits: control builds B1 to B3 |
| A6 | Analog loop: 4-20 mA 2-wire sensor, burden, broken wire, fault threshold | Waits: B1 to B3 |
| A7 | Ground loop: earthed output into earthed input, add an isolator | Waits: B1 to B3 |
| A8 | Fieldbus plan: PROFINET line and ring, device names, the 100 m rule | Waits: B1 to B3 |
| A9 | IO-Link: replace three sensors with a hub | Waits: B1 to B3 |
| A10 | Remote I/O: move a section's wiring to a remote station, count the cable saved | Waits: B1 to B3 |
| A11 | Shield and segregation: a VFD cable beside an analog cable, run the EMC check, fix it | Ships today |
| A12 | I/O list: generate the plan with spares and fail-safe NC choices | Ships today (PLC address plan, I/O list) |
| A13 | Crane capstone: pendant, limits, brake logic, radio receiver in one project | Partly today; finish after A5 to A10 |

Also in L14 and not in the research list because the app has them today: the Controller panel, Cogs
(model a device), fault scenarios and "Why is this lit or dead?". They give three more lessons that ship
now; A1 to A4 use them.

## Open questions for the owner (from the research)

- Which fieldbuses do your machines use (PROFINET most likely)? Sets the order of A8 to A10.
- Earthed 0 V or floating in your standard designs? Sets A7.
- Licensed copies of ISO 13849-2, IEC 61800-5-2 and IEC 62046 would let the safe-stop and muting lessons be
  checked against the real text.
