# Crane project checks

Rule pack `novo_checks::crane` (`crates/novo-checks/src/crane/`): 75 checks in eight groups (A to H), a
commissioning checklist (group I) and the export lessons for generators (group J). It is a pure engine over a
plain-data `Model`; an adapter fills the model from a project (or from an exchange file for group A) and calls
`run` or `run_with`. Nothing in it edits the project.

## Structure

| Part | File |
| --- | --- |
| Input model | `model.rs` |
| Severities and thresholds, one table per group | `data/crane-checks.rules.toml`, read by `settings.rs` |
| Checks | `a_export.rs`, `b_drawing.rs`, `c_connections.rs`, `sizing.rs` (D), `e_safety.rs`, `f_naming.rs`, `g_parts.rs`, `h_docs.rs` |
| Checklist (I) and lessons (J) | `i_manual.rs` |
| Design report and mapping to generic rules | `report.rs` |

## Rules of the engine

- A group with no data in the model reports nothing; unknown values (`None`) are reported as information and are
  never guessed.
- Severity comes from the catalogue default and can be overridden per check id in the rules file `[severity]`.
  Where no severity is stated the default is `warning`; `error` where a wrong result breaks an import
  or a function. Group D bands (setting against nameplate current) decide warning or error by the numbers.
- Thresholds live in one table per group. A recurring warning in a good project is fixed by correcting the table.
  Tables whose `basis` is `assumed` are listed as "to be confirmed" in the design report.
- The naming rule of the active profile is passed in as `Context::rule` (a `StandardRule`); without it F01 and H02
  stay quiet. `LetterPageColumn` is a plain reference implementation.
- Findings are sorted by group, check id, subject and message, so two runs on one model give one report.

## Adapter contract

The adapter computes graph facts that the checks take as given: whether a pin has a wire, which devices lie in
series with a coil, the phases reaching a winding, whether a PE or N run is broken. The checks own the rules
applied to those facts (junction shapes, interruption-point pairing, contact numbering, sizing bands, E-stop path
logic, naming and parts consistency).

## Tests

`crates/novo-checks/tests/crane_checks_*.rs`: the synthetic reference cases (T1, H1, D1, D2, S1, E1, E2) as
fixtures with no findings, one mutation per check, edge cases, a guard that every catalogue id is exercised by a
test and that every mapping names an existing generic rule.

## Checks and generic rules

| Id | Default | Check | Generic rule |
| --- | --- | --- | --- |
| A01 | error | Object ids unique; devices, cores, junctions and interruption points share one id space | new: exchange-file ids (one shared id space) |
| A02 | error | No empty language-tagged text | new: exchange file only |
| A03 | error | Every symbol is in the target library | new: exchange file only |
| A04 | error | No semicolon inside a text | new: exchange file only |
| A05 | warning | Pages numbered continuously and uniquely | `DuplicatePage`: adds continuity of page numbers |
| A06 | error | Project data filled, no placeholders left | new: project data placeholders |
| A07 | warning | Revision line filled | new: revision line |
| A08 | warning | Every page has a title | new: page title |
| A09 | warning | Objects are on a page and inside it | new: exchange file placement |
| A10 | warning | No two symbols on one spot | new: exchange file placement |
| A11 | warning | File name does not end in a dot | new: exchange file name |
| B01 | error | Junction sides meet something; corner where the line ends, T where it continues | `DanglingJunction`: adds corner, T and rail-cut rules |
| B02 | warning | Facing connection points with nothing between connect over any distance | new: auto-connect of facing points |
| B03 | error | Stacked terminals must not connect field sides of a device drawn with cores | new: stacked terminals with a drawn field device |
| B04 | error | Height index present on every schematic page | new: height index per page |
| B05 | error | Displayed tag shows a foreign function code | `DisplayedTag`: adds the foreign function code rule |
| B06 | error | Every interruption point is paired by its full name | `LoneInterruption`: adds the near-miss hint |
| B07 | error | Every interruption point is connected on its page | new: point connected on its page |
| B08 | error | Pairing name is the full explicit name (function, location, name) | `AmbiguousInterruption`: adds explicit function and location |
| B09 | error | A pair spans two pages | new: pair on one page |
| B10 | info | Crossings without junction | new: information only |
| B11 | info | Texts inside the frame | new: texts inside the frame |
| C01 | warning | Device connection points are connected | `UnconnectedPin`: same |
| C02 | warning | Terminals and plug pins are used | `UnwiredTerminal`: same |
| C03 | warning | Wire ends end on a facing connection point | `StrayWireEnd`: same |
| C04 | error | Every coil has contacts and every contact a coil | `NoMainFunction`: adds a coil without contacts |
| C05 | error | Contact numbers match NO or NC | `ContactType`: same |
| C06 | error | Contact numbers exist on the relay type | `ContactPosition`: adds numbers against the relay type |
| C07 | error | A contact is drawn once | `ContactDrawnTwice`: same |
| C08 | warning | No larger relay than needed | `RelaySize`: same |
| C09 | error | No two sources or two voltages on one conductor | `PotentialConflict`: adds two sources and two voltages |
| C10 | warning | Supply voltage only on the supply code, control voltage only on the control code | `VoltageClassMix`: adds the supply and control code rule |
| C11 | error | PE and N continuous | `ConductorContinuity`: same |
| C12 | warning | Cable cores: count, size and use | `CableCore`: adds count, size and use |
| C13 | warning | Every terminal has a number and a strip | `UnnamedTerminal`: same |
| C14 | error | Every motor winding can get three different phases | `MotorPhases`: same |
| C15 | warning | Every coil between control voltage and 0 V | `CoilSupply`: same |
| C16 | warning | Neutral only at the supply and external devices | `NeutralUse`: same |
| C17 | warning | Plug pins wired on both halves | `PlugPinOneSided`: same |
| C18 | info | Plug pin overview | `PlugPins`: same |
| D01 | warning | Breaker setting against nameplate current (0.95-1.10 ok, 0.85-1.25 warning, else error) | `PartRating`: adds the 0.95-1.10 and 0.85-1.25 bands |
| D02 | error | Setting inside the breaker's setting range | new: setting inside the breaker range |
| D03 | error | Selectivity downwards: a downstream breaker is not larger than its upstream breaker | new: selectivity by rated current |
| D04 | warning | Main protection against the sum of its branches (below 0.6 x sum) | new: main protection against its branches |
| D05 | error | Contactor AC-3 rating at least the motor current it switches | `MotorStarter`: adds the switched current per contactor function |
| D06 | warning | Contactor AC-3 rating at least the factor of the rule table | new: rule-table factor |
| D07 | error | Cable size against the upstream protection | `CableRating`: estimate by ampacity table |
| D08 | warning | Control transformer primary protection and coil load | new: control transformer |
| D09 | warning | Plausible nameplate (speed and duty) | new: plausible nameplate |
| D10 | warning | Motor symbol type equals the nameplate type | new: symbol type against nameplate |
| D11 | warning | Every breaker shows its setting | new: setting shown |
| D12 | warning | Drive output current at least the factor times the rated motor currents | new: inverter output against motor currents |
| E01 | error | E-stop removes every motor's supply through a contactor only a safety relay can energise | new: E-stop path |
| E02 | warning | Faults block hoisting, not lowering | new: fault behaviour of hoists |
| E03 | warning | Thermal monitoring at every motor | new: thermal monitoring |
| E04 | warning | Lamp states in rest, E-stop and each fault | new: lamp states |
| E05 | info | What each limit cuts | new: information only |
| E06 | warning | Temperature relay supplied from the supply side | new: temperature relay supply side |
| E07 | error | Channels A and B of one function not in one moving cable | new: separate channels |
| F01 | warning | Device names follow the naming rule (letter, page, column) | `TagRule`: same, rule supplied by the profile |
| F02 | warning | One tag has one type and one article | new: one tag one type and article |
| F03 | info | A short tag under two codes | `SameShortTag`: same |
| F04 | warning | Displayed tag letters equal the real tag | `DisplayedTag`: same |
| F05 | warning | Plug and socket halves of one connection keep one number | new: plug halves keep one number |
| G01 | warning | Every cabinet device has a part | `MissingPart`: restricted to cabinet devices |
| G02 | warning | Type text matches the part | new: type text against part |
| G03 | warning | Coil voltage matches the control voltage | new: coil voltage against control voltage |
| G04 | info | Unusual (not preferred) part | new: preferred parts |
| H01 | warning | Structure codes are standard codes and present in the structure table | `StructureCode`: adds the project structure table |
| H02 | warning | Cable numbers and strips follow the standard | new: profile naming of cables and strips |
| H03 | warning | Every page has column titles or an explanation | new: column titles or explanation |
| H04 | warning | Open points list present | new: open points list |
| H05 | warning | The "automatically generated" stamp is removed | new: generated stamp |
| H06 | warning | Report pages present | new: report pages |
| H07 | warning | Design report and lists next to the project | new: design report and lists |

## Adapter from a project

`crane::adapter::from_project(&Project) -> Model` reads what the project model records (pages, devices, symbols,
wires, junctions, terminals, cables, parts) and the crane facts that have no field of their own from properties
under the `crane.` prefix. A missing property means unknown: the check says so and nothing is guessed.
The group E facts are traced through the netlist (`crane::trace`): the contactors every supply path of a motor
crosses, and the series devices on each way a contactor coil can be energised. `from_project_with` also takes
`Extras` (design report and lists present, standard structure codes, structure table) for the documentation facts.

| Property | Meaning |
| --- | --- |
| `crane.kind` | motor \| breaker \| contactor \| inverter \| transformer \| rcd \| rcbo (a residual-current device carries the neutral: not a C11 break) |
| `crane.unit` | motion unit the device belongs to |
| `crane.role` | bridge \| crab \| hoist (motor) |
| `crane.fast_a / crane.slow_a` | nameplate currents of the windings (motor) |
| `crane.rpm / crane.ed_percent` | nameplate speed and duty (motor) |
| `crane.symbol_type / crane.nameplate_type` | type text on the symbol and on the nameplate (motor) |
| `crane.rated_a / crane.range_min_a / crane.range_max_a / crane.setting_a` | breaker |
| `crane.shows_setting` | the setting is printed on the sheet (breaker) |
| `crane.protects` | unit:NAME \| transformer:TAG \| load:AMPS (breaker) |
| `crane.upstream` | tag of the breaker upstream (breaker) |
| `crane.ac3_a / crane.function` | contactor rating and direction \| slow \| fast \| large \| small \| line |
| `crane.output_a / crane.input_a` | inverter currents |
| `crane.rated_va / crane.primary_a / crane.coil_loads` | control transformer; coil loads as `pull:hold;pull:hold` |
| `crane.cross_section_mm2 / crane.protected_by` | cable (on the cable) |
| `crane.half` | plug \| socket (connector) |
| `crane.type_contacts / crane.family_sizes / crane.type_size` | relay type data, comma separated |
| `crane.column / crane.type_text / crane.in_cabinet / crane.control_v` | naming and parts facts |
| `crane.class / crane.switches_neutral / crane.neutral` | potential class (supply \| control \| ...), switch device opens the neutral, neutral use: supply \| external \| carrier (nets) |
| `crane.guide / crane.column_titles / crane.explanation` | on texts: height index guide name, ruler titles, explanation block |

Nothing is left empty by design except what the caller must supply through `Extras`: the exchange file of group
A (`Extras.export`; ids, language texts and library names are assigned by the exporter, so the project cannot
supply them), the documentation facts, the standard structure codes and the function codes. Without them those
checks stay silent. `crates/novo-tests/tests/crane_checks_examples.rs` runs the adapter and all groups over the
seven crane examples of the kit: deterministic, every finding names a catalogue check, and no sizing error comes
from a property the example does not state. The adapter itself takes milliseconds; the example build dominates.

Geometry facts (`adapter_geometry`): every pin with a direction is a facing point, wired when a wire ends on it;
the body of a symbol is taken as the hull of its pins (symbols with one pin have none) and blocks a connection
that runs through it; stacked terminals are terminals of one strip and position on consecutive levels; crossings
are horizontal and vertical wire segments that meet strictly inside both, marked when a junction sits on the point.
Positions are in hundredths of a millimetre.

Two allowances in the checks are settings or markers, not silent rules: `fan_out_min` in the `[b]` table of the
rules file (an interruption-point name on that many pages or more is a deliberate fan-out and not unpaired, B06;
0 turns it off), and the `crane.switches_neutral` marker or an rcd/rcbo `crane.kind` for neutral poles (C11).
