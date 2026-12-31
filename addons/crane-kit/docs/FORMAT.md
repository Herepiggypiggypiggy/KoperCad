---
name: options-format
description: Module-set TOML layout used by the option templates (pages, devices, wiring, variants, cases)
---
# Module-set layout of the crane kit option files

Kind `module-set`, suffix `.module-set.toml`, add-on API 3. This is the layout the option files use; it follows the usual page-template idea (a page template declares function, location, devices on guide heights, rails, interruption points, terminal and cable slots, nameplate slots, repeat blocks and conditions). 

## Tables

| Table | Keys | Meaning |
| --- | --- | --- |
| `[module_set]` | `id`, `version`, `language_source`, `requires_profile`, `requires_rules`, `basis` | one per file |
| `[[param]]` | `name`, `type` (bool, int, number, enum, text), `default`, `values`, `doc` | wizard inputs this file reads (shared ones live in `options-common`) |
| `[[part_slot]]` | `id`, `kind`, `spec`, `basis`, `source` | a capability the generator fills from the parts catalogue or from a `Decision`; never an article number |
| `[[module]]` | `id`, `card`, `title`, `function`, `location`, `when`, `excludes`, `basis` | one card (option) |
| `[[module.variant]]` | `id`, `title`, `when`, `basis` | alternative inside a card; exactly one is active when the module is |
| `[[module.page]]` | `id`, `title`, `function`, `location`, `kind` (circuit, report, layout), `when`, `repeat`, `guide_text`, `explain` | page template |
| page `devices` | inline rows `{id, tag, symbol, col, guide, slot, note, when, repeat}` | `tag` is letters only; the number comes from the page-and-column rule; `guide` is a role of the profile frame |
| page `wires` | rows `[from, to, note]` | `rail:NAME` for a rail (placeholders allowed, such as `{feed}`), `PE`, `ip:NAME`, `term:-T4/function`, `tag.pin` or `id.pin` for a device pin |
| page `ips` | rows `{name, partner}` | interruption points; `partner` is a page id in this file or `ext:<id>` for a core page; names are explicit on both ends |
| page `terminals` | rows `{strip, fn, proposed}` | allocated from the strip tables |
| page `cables` | rows `{class, cores, from, to, note}` | numbered from the cable class table |
| `[[module.rule]]` | `id`, `text`, `basis` | engineering rule the generator or checker applies |
| `[[module.check]]` | `id`, `severity`, `text` | rule-pack check the module needs |
| `[[module.test]]` | `text`, `variants` | test on the machine, printed in the commissioning checklist; no `variants` means all |
| `[[checklist]]` | `id`, `text` | desk check of the whole project, printed first in the commissioning checklist |
| `[[module.case]]` | `id`, `input`, `expect` | reference case (also copied to `cases/`) |

## Condition language

`when` is a list; all entries must hold. Entry forms: `name` (true), `!name`, `name == 'text'`, `name != 'text'`, `name >= 2`, `name in ['a','b']`. Names are wizard parameters (dotted). Repeat forms: `per_motor:bridge`, `per_unit`, `per_direction`, `per_device`, `per_zone`, `per_drive`.

## Placeholders

`{crane}` crane index, `{unit}` hoist unit index, `{panel}` panel index, `{n}` repeat index, `{dir}` direction word of the repeat (after the facing rule). Text never contains a semicolon.

## Marks

`basis` is `default` (editable default), `doc` (public norm or maker document), `derived`, `assumed` (to confirm). `proposed = true` on a strip, terminal, rail or cable class marks an addition to the neutral profile that the standard profile has to accept (needs profile review).

## Additional layout rules

1. Device key `id`: optional page-local handle. Wires refer to `id.pin` when several devices share one letter tag.
2. Placeholder `{nn}` is `{n}` zero-padded to two digits (rail names such as `M_TRV01_U1`). A `repeat` may be a comma list for nesting, for example `per_unit,per_motor:crab`.
3. Optional `when` on wire, terminal, cable and interruption-point rows.
4. Reading rule: a wire whose endpoint device is absent (its `when` is false or its repeat is empty) is dropped, not an error.
5. Repeat forms: `per_unit`, `per_motor:<motion>`, `per_direction`, `per_group`, `per_input:<key>`, `per_device`, `per_zone`, `per_drive`, an integer, or the name of an integer context key. A module id in `excludes` may end in `*` (prefix) or `.*` (the module and everything below it).
6. Context keys such as `collision_side` and `end_limit_side` (values `ahead` and `astern`) come from the facing rule and can be used in `when`.
7. Interface ids other files refer to with `ext:`: module `core.estop` (interruption points `ES_A_FROM_SAFETY`, `ES_A_TO_SAFETY`, `ES_B_FROM_SAFETY`, `ES_B_TO_SAFETY`, `RESET_REQ`; page `feedback`, points `FB_MAIN_ON`, `FB_ESTOP_ACTIVE`, optional `FB_*`), and `hoist.selection` (points `SEL_U1`, `SEL_U2`).
8. Wire rows are a list `[from, to, note]`, or a table `{from, to, note, when}` when they carry a condition.
9. Wire endpoints: `rail:NAME` (placeholders such as `{feed}` allowed), `PE`, `ip:NAME`, `term:-Tn/function`, `id.pin`. Endpoints may be joined with `&` into one node: `Qf.2&Qb.6` means both pins on the same net. `id.pin:f` is the field side of a terminal pin, no suffix is the panel side. A terminal pin is named by the terminal function, for example `Xm.U1`.
10. Optional `repeat` on terminal and cable rows, same forms as the device repeat. A wire that touches a repeated device is instantiated once per repeat index with `{n}` and `{nn}` substituted.
11. Device key `parent = "<page id>.<device id>"`: a contact or coil part of a device drawn on another page of the same module. It takes the tag of its parent, the page-and-column rule gives the parent the number.
12. Further repeat names: `motors.<motion>.per_drive` (integer count of motors divided by the number of drives, only the bridge splits over several drives) and `hoist_units`. Crab and hoist have one drive per unit.
13. Further placeholders: `{upanel}` is `H{unit}P1` with a separate crab cabinet, else `P1`. `{feed}` is the power rail prefix of a unit, `MC` for unit 1 and `MD` for unit 2. PTC chain segments for motor index `{n}` of a drive: `{sa}` is the segment of lead a, `{sb}` is `{sa}` plus 1, `{s0}` the first and `{s9}` the last segment of the drive, all zero-padded to two digits. For drive k of g drives with m motors each, `{sa}` = (k-1)(m+1) + local motor index.
14. Part-slot `basis` may also be `catalogue` (value from a parts file with a public source per row). A cable row may carry `screened = true` (EMC gland and screen on both ends).
15. Rails are scoped by location: a unit cabinet starts the same rail names from its arrival terminals, and the cable between the terminal blocks links them.
16. Repeat `per_drive:<motion>` (crab or hoist) repeats once per drive of that motion of the current unit (one per unit today). `per_drive` without a motion is the bridge. `motors.<motion>.per_drive` is the integer motor count per drive. Placeholders `{feed}`, `{upanel}`, `{sa}`, `{sb}`, `{s0}`, `{s9}` and `{nn}` are listed in items 2 and 13.
17. A bare repeat name such as `per_panel` or `per_socket` reads as an integer context key of that name. In conditions, the keys `{n}` and `{unit}` take the pass values of the repeat that is being expanded.
18. A wire that is a core of a multi-core cable carries `cable = "<class>:<start device id>"`. It names a row of the page's `cables` list whose `from` is that start device id, so the generator creates one cable object and numbers its cores. The tag is on the wires between the two devices the cable joins (controller cable, sensor and encoder cable, reel cable, limiter cable, link cable). A cable shown on two pages carries the tag on the page that lists its cores and has a row on both pages.
19. Device key `block = k` (terminal strip devices only): when a page draws several blocks of the same strip rows (rows with `repeat = "per_motor:..."`), the device uses the k-th repeat of those rows. Without the key the first repeat is used. Two devices of one strip on one page never share a repeat.
20. Devices on one page that carry the same `repeat` are instanced together: a wire between two such devices joins instance n of one with instance n of the other, never one instance with all instances of the other. Rails named with `{nn}` take the instance number. A device without `repeat` joins every instance (for example a shared breaker feeding several motor blocks through a junction block).
21. Interruption point partner `outside:<what>` marks a point whose other end is outside the project (for example `outside:existing_control`, the sheets of a control that is not drawn here). It is paired with nothing and is not a missing partner: the generator lists it as an interface point (`Report::interface`) so the person knows which points to connect on the other control's sheets.
22. A collecting line: an interruption point whose name starts with `BUS_` and whose partner is `bus`. Any number of points of one crane share it and form one net that nothing feeds. The Control on circuit reads `BUS_MOVING` (a motion is commanded) and `BUS_TRIPPED` (a motor protection has tripped) this way.
23. Two cranes in one project are two installations. Each crane's potential names carry its number (`C1.SIG_HST_UP`, `C2.SIG_HST_UP`; `PE` is shared). Interruption points pair within a crane; only the tandem link's status points (`TDM_...`) pair from one crane to the other. A point with no partner on its own crane stays open.
