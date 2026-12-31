# PW-B-318: when two names on one wire are a short circuit

Rule: the simulation reads a name as a source of that name. Two names met on one conductor are a
short circuit, unless the project states that one is a further name of the other (potential property
`continues`, the other potential's id, so no rename breaks it; Inspector field "Same conductor as" on a potential feed; example specs `[continues]`;
crane module sets `continues = [[rail, "rail:NAME" or "<device>:<output>"]]`). Nothing is read
from the spelling of a name. A name on a converter's output is a source of its own and continues
nothing. A phase is never a neutral or an earth, and plus is never minus (signal names fit either).
Names that continue each other state nothing. The field refuses all of these with a sentence. All
that reads the result (motors, lamps, coils, meter) sees one conductor under its first name. Where the program can't tell, it shows the short.

Table test: `only_what_the_project_states_is_read_as_one_conductor` (crates/novo-sim/tests/it/devices.rs).
Every drawing powered up: crates/novo-tests/tests/power_up_no_short.rs.

| Case | Stated | Result |
| --- | --- | --- |
| L to N; L1 to L2; plus to minus; 1L1 to 2L1 | nothing | short |
| 24 V to 0 V by way of a signal wire | nothing | short |
| L1 to L2 by way of a wire U | nothing | short |
| Signal output onto 0 V | nothing | short |
| 230 V onto a transformer's 24 V output through two contacts | nothing, or "24VAC continues L1" | short |
| Two converter outputs joined | nothing | short |
| Rail behind a breaker on a converter output | CC continues T:L+ | T:L+ |
| 230 V onto that rail | CC continues T:L+ | short |
| L2 to motor wire V1 | nothing | short |
| L2 to motor wire V1 | V1 continues L2 | L2 |
| Reversing starter, forward | U continues L1, W continues L3 | L1 |
| Reversing starter, both contactors in | same | short |
| Rails behind a distribution block (default crane) | MB1, MC1 continue MA1 | MA1 |
| The same with the incoming name out of sight | same | one rail, no short |
| Rail stated through another | MD1 continues MB1 continues MA1 | MA1 |
| Rails behind a block, unstated | nothing | short |
| Second phase bridged onto stated rails | MB1, MC1 continue MA1 | short |
| Rail stated for one phase, wired to another | MB1 continues MA1, wired to MA2 | short |
| Names that continue each other, or a chain that runs into a circle | | short |
| Neutral continues a phase, minus continues plus, a phase a neutral through a signal name | | short |
| Reversing starter in reverse, motor wires stated (limit: do not state wires that swap phases) | U continues L1, W continues L3 | short |
| Motor fed by two names of one conductor | MB1 continues MA1 | one phase, not two |

Known limit, the same on main: the engine does not carry a name into a net that names itself, so two
names placed directly on the two sides of one single contact are not reported as a short; a wire or
second contact between them is needed. This change does not touch that.

Known limit, the same on main: generated wizard cranes with two motors on one drive output name the
same winding wire once per motor (`M_TRV01_U1`, `M_TRV02_U1`), which shows as a short at rest. Only
the default crane is stated and checked.

Known limit: a project drawn before this change (a crane generated earlier) has no statements, so
a distribution block behind the main contactor still shows a short until the field is set on each
rail or the project is generated again. That is what main does today.
The private template source of the crane module sets needs the same `continues` lines, or the next
`scripts/sync-crane-kit-data.sh` drops them.

## Where a potential is created, copied, renamed, merged or removed

A statement holds the id of the potential it names. Every place that can change which id a name has,
or copy a potential elsewhere, and what happens to a statement there:

| Place | What happens to a statement | Test |
| --- | --- | --- |
| Append a project; site builder (`append_stamped`) | put through the same id map as the potentials; a rail already there takes it only if it states nothing and no circle would form | novo-workflow `append.rs`: three tests |
| Paste, library clips, insert pages from another project | the named potential travels in the clip; same map and rule | novo-workflow `clipboard.rs`: `a_pasted_statement_points_at_the_same_name_in_another_project` |
| Copy, paste, duplicate inside one project | names match, nothing changes | same rule as above |
| Rename a feed's label | when the last feed leaves a name, followers move to the new name; the new name takes the statement if it has none | novo-editor `feed_names.rs`: renamed rail, two feeds, existing name |
| Set potential on feeds | same | `set_potential_on_all_feeds_of_a_rail_moves_the_statements`, `a_rail_split_over_two_names_moves_nothing` |
| Number automatically (phases), including swaps | same; in a swap each statement moves with its conductor | `number_automatically_takes_statements_with_the_conductors_when_names_swap` |
| A provisional feed name gives way and is removed | same | `a_provisional_name_that_gives_way_takes_its_followers_along` |
| Merge two potentials | followers move to the kept one; its own statement stays | `a_merge_moves_the_followers` |
| Rename in place (find and replace, a source's name following its device) | id stays, nothing to do | novo-tests `power_up_no_short.rs` rename test |
| New potential (wiring, sources, placing, supply feeds, scripts, examples) | states nothing | no change |
| Example spec `[continues]` | ids put on after the sources are declared; an unknown name stops the build | novo-examples `spec.rs` |
| Delete a feed | the potential stays, so does the statement | no change |
| Revisions restore, save and reopen | whole project, ids kept | no change |

A name split over several names keeps the statement on the old name. It then joins nothing, so two
names meeting show as a short and the user states it again.
