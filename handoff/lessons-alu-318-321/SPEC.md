# Feature spec: what ALU-318 and ALU-321 need from the app

Written 2026-12-15 by the ALU-318/321 lesson thread. Every item says what is missing today (checked in the
code on main 334c5bd), what to build, the anchor ids and check kinds the lessons already name, and which
lesson step it unlocks. "Norm-free" means it can be built without any standard in hand. Items marked
WAITS need norms that are not summarised yet: do not build them from memory.

## A. Hazardous areas (ALU-318)

What exists today: project key `plant.zone` (dropdown "Hazardous zone on site", Electrical inputs > Plant),
device key `zone`, part key `ex_marking`, and `novo_checks::plant` which writes two lines: "The plant has zone N but
no device says it sits in one: give those devices a zone" (info) and "<tag>: in zone N but no Ex marking is stated on its
part" (warning). Nothing lets a person set the device key or the part key from the screen.

| # | Item (norm-free) | Build | Unlocks |
| --- | --- | --- | --- |
| A1 | Device zone in the Inspector | A row `zone` under Calculation inputs (`DEVICE_INPUTS` in `app/inspector.rs`): drop-down "not stated, 0, 1, 2, 20, 21, 22" (`plant::ZONES`), one undo step, applies to every device letter. Anchor `inspector.zone`. Also the row `ip_required` (already read by the check). | alu-318-device-zone steps zone-m1, zone-b2 (the `field` checks already work, only the anchor is missing) |
| A2 | Marking text on the part | A text column `ex_marking` in the Parts table and its CSV/Excel import, shown in the Inspector part block. Anchor `parts.ex_marking`. Stored as written, never parsed. | step marking-text |
| A3 | Zone on a location | `zone` on a structure (location such as +FLD). Devices inherit it unless they state their own; the Inspector shows "from +FLD"; the check reads the effective zone; the Navigator shows a zone chip on the location. Reason: zone follows place (the lesson says so) and 40 devices should not be edited one by one. | device-zone lesson gets a step "put the whole +FLD location in zone 1" |
| A4 | Learn support for project properties | (a) anchors in the Electrical inputs window: `electrical.zone`, `electrical.earthing`, `electrical.ip_min`, `electrical.networks`; (b) a check kind `project_field = { name = "plant.zone", equals = "1" }` in `novo-learn::check` reading `project.info().properties`; (c) a solve op `set_project_field = { name, value }` so the replay can run it. | alu-318-site-zone step set-zone gets `expect` and `solve` instead of `manual` | (DONE in PR 3017)
| A5 | Word clash | Cabinet layout findings say "Device in the wrong zone ... middle zone" (rule `* zone=middle`). A learner meets that beside the explosion zone. Rename the user-visible layout word (for instance "band" or "area of the plate"); the rule key may stay. | removes the warning sentence in alu-318-site-zone step read-note |
| A6 | Show and list zones | Zone label on the schematic page header of a zoned location; 3D cabinet tints the zoned side; a report "Ex equipment list" (tag, description, zone, marking, part, location) next to Device list; column in the Parts list. | later lessons |

WAITS (needs the standard, do not start): the meaning of each zone and the classification method (IEC 60079-10-1, -10-2,
directive 1999/92/EC); decoding a marking, equipment category, EPL, gas and dust groups, temperature classes (IEC 60079-0,
directive 2014/34/EU); rule "part suits zone" (category or EPL against zone, group against gas, temperature class against
the substance); protection concepts d, e, i, p, n, m, t and which fits which device (IEC 60079-1, -7, -11, -2, -15, -18, -31);
intrinsically safe loops: symbols for barrier and isolator, entity parameters, cable capacitance and inductance checks
(IEC 60079-11, -25); wiring rules: entries and glands, segregation of intrinsically safe circuits, bonding, terminals,
inspection (IEC 60079-14, -17, -19); motor on a drive in a zone. Each of these also becomes lessons 3 to 6 of ALU-318 (concepts,
marking, intrinsic safety, wiring), already planned in handoff/lessons-alu-318-321/ROADMAP.md.

## B. Energy efficiency (ALU-321)

What exists today: the single-line diagram gives a power and a current per load (typical efficiency 0.865 and power factor
0.80 for 2.2 kW, marked with a tilde: `novo_sim::network::typical_motor`, `novo_checks::single_line`); device inputs
`power_w`, `flc_a`, `cyclic_duration_pct` (a start-heating input, not energy); the Heat panel lists each device's loss;
the symbols `energy_meter`, `current_transformer`, `wattmeter`, `power_factor_meter`, `hour_counter` exist with letter P.
There is no hours, no kWh, no profile, no meter reading anywhere. Overlaps with TIN-214 (energy estimate lane): build one engine.

| # | Item | Build | Unlocks |
| --- | --- | --- | --- |
| B1 | Efficiency and power factor of a motor | Inspector rows `efficiency_pct` and `power_factor` for motors. Today `novo-sim` reads keys `efficiency` (fraction) and `power_factor`, `motor_start` reads `efficiency_pct`: unify on `efficiency_pct` and `power_factor`, keep reading the old key. Typical values stay the fallback and stay marked with a tilde. | plate-to-kwh gets a step "type the efficiency from your own plate" with a `field` check |
| B2 | Load profile | Per load, key `load_profile`: lines `hours; load` where load is kW or percent of rated (as `plant.networks` stores lines). Inspector section "Load profile" with a row editor and a total that warns above 8 760 h. Anchors `inspector.profile`, `inspector.profile.add`. | load-profile gets real steps |
| B3 | Energy estimate engine (new module `novo_checks::energy`, pure) | Per load: input kW = shaft kW / efficiency, kWh per year = sum over the profile, plus standby energy (B4). Sums per feeder, page and project; every figure says stated or typical; per-load share. Calculations tab "Energy" and report `report.energy` ("Energy summary"). Tests against hand-worked cases (the numbers printed in the lessons are the first test cases). | plate-to-kwh and load-profile final steps |
| B4 | Idle power | Device key `standby_w` (power when the machine is stopped) defaulting to the part's `loss_w`; project key `energy.idle_hours`. Heat panel total as the default source. A "what if switched off" row. | standby |
| B5 | Drive against throttle | Motor key `load_type = pump` (fan exists for starting), `static_head_pct`, drive loss from the part. Window "Drive savings" (Check or Simulate menu): kWh per year fixed speed with throttle against speed control, for the profile of B2, using the cube law with the static head share, drive loss and motor part-load efficiency; price per kWh in project settings `energy.price_per_kwh`; simple payback. Honest label: model. Validation: zero static head gives the cube law exactly; one published case checked by hand in the test. | drive-savings gets an action step |
| B6 | Reactive power | Per load kvar and kVA from `power_factor`; single-line shows kVA and kvar at the supply; a calculation "kvar to reach target power factor" (no detuning: ALU-308). | power-factor |
| B7 | Metering | Meter keys: `meter.measures` (feeder or device tag), `meter.ct_ratio` (A/A) for a meter with a current transformer, `meter.output` (none, pulse, Modbus, M-Bus). Checks: a CT-connected meter with no CT, a meter that measures nothing. Report "Metering plan" (what is measured, where, how it leaves the cabinet) and the signal rows into the I/O list for a pulse output. | metering gets steps for the part, the output and the I/O list |
| B8 | Live meter | In the live view a meter box shows kW and accumulates kWh over the simulated time from the network solver's motor powers. Anchor `live.meter`. | metering last step |
| B9 | Lesson engine | Nothing new needed: `field`, `predicted`, `command`, `selected` and `device` checks cover the lessons. If B3 ships a Calculations tab, add its anchor `calc.tab.energy` (registry). | |

WAITS (needs the standard): efficiency class values and limits (IEC 60034-30-1, IEC 60034-2-1); meter accuracy classes and
installation rules (IEC 62053, IEC 61557-12); anything about standby limits. NEN 1010-8 ch. 81 IS held (handoff/norms,
summary nen-1010-710-81-figures.md): metering accuracy classes (table 81.2) and PMD-I/II/III (table 81.1) are used in
alu-321-metering, the 1 per mille self-consumption rule (81.10.2.2.3) in alu-321-standby. No engine test backs these quotes. Chapter 83 of NEN 1010 (metering and monitoring) is summarised but
is about prosumer installations, so the lessons do not cite it.

## Upgrade map: step to flip when an item ships

| Lesson | Step | Item |
| --- | --- | --- |
| alu-318-site-zone | set-zone | A4 (then status ready candidate) |
| alu-318-device-zone | zone-m1, zone-b2 | A1 |
| alu-318-device-zone | marking-text | A2 |
| alu-321-plate-to-kwh | new step after read-m1 | B1, then B3 |
| alu-321-load-profile | read-calculations replaced | B2, B3 |
| alu-321-drive-savings | new step after select-drive | B5 |
| alu-321-power-factor | compare | B6 |
| alu-321-standby | read-heat | B4 |
| alu-321-metering | tag, reading | B7, B8 |
