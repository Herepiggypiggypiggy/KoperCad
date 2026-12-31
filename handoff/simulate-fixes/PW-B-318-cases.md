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

## The statement and when it is followed

A statement holds the other potential's id and what gave each of the two names when it was made
(feed arrows, source pins, supply terminals, wires). One function, `novo_sim::same::statements`,
decides for the live view, the field, copying and the Issues list: it is followed only while both
potentials exist and each is still given by one of the recorded things, and kinds, converter and
circle rules allow it. No operation moves a statement. One that is not followed shows the short and
an Issues line that points at what it was about.

## Every operation that creates, copies, renames, merges or removes a potential

| Operation | What happens | Test (`novo-tests/tests/same_conductor_walk.rs`) |
| --- | --- | --- |
| Rename in place (find and replace, a source's name following its device) | same conductors, followed | walk, `power_up_no_short.rs` |
| Retype a feed, set potential, number automatically | followed only while each name is still given by a recorded thing | walk |
| Retype one of several feeds of a rail | the rest keep the statement; the retyped one states nothing and shorts | walk |
| A source pin or supply terminal still gives the old name | stays with that name | `a_name_still_given_by_a_source_pin_or_terminal_keeps_the_statement` |
| Merge | not followed | walk |
| Draw a feed again, or cut and paste it | new object: not followed, state it again | walk, `a_cut_and_pasted_feed_has_to_be_stated_again` |
| Copy and paste inside one project | nothing is stated or changed | `a_paste_never_states_anything_between_names_the_project_has` |
| Append, paste, library clips, insert pages, site builder | taken over only when both names are new to the project; if one was there, an Issues line asks | `pasted_and_appended_copies_hold_only_between_two_new_names` |
| Delete an unrelated feed, undo, save and reopen | followed | walk, `saved_and_opened_again_the_statement_holds` |
| Stated again, or emptied, where the Issues line points | the line goes | `stating_again_or_emptying_clears_the_line` |
| Example builds and the crane configurator | stated after the last step that names feeds | `the_default_crane_as_built_has_no_statement_that_is_not_followed` |
