# Crane kit planning tables: sources

`addons/crane-kit/pack/data/parts/crane-tables.parts.toml` holds the rows the drive design may pick from (lane L2 of the
crane configurator port). The rows are our own planning values: no maker, no type number and no maker figure (the rows
that quoted a maker's catalogue were removed on 2026-12-25 because that maker's terms do not allow reusing its data).
Every deciding value is `estimated`, so the sizing does not use it: it falls back to the generic ladders of the rule
file and the report says so. Reading rule: only a `typed` value (a person entered it) or a value from a data sheet the
person holds is used for a pick.

| Rows | Deciding values | Source |
| --- | --- | --- |
| Contactors, AC-3 9 to 95 A (11) | AC-3 current | our own planning ladder |
| Motor protection breakers, setting ranges 0.1 to 32 A (15) | thermal setting range | our own planning ladder |
| Frequency drives, 0.37 to 15 kW (12) | output and line current | our estimate from motor power, efficiency and power factor |

Rows hold no price and no customer or order data. To size from a real maker's table, enter its rows with `typed`
values (or the add-on's parts import) after reading that maker's terms.

How the numbers are used (`crates/novo-examples/src/crane_profile/tables.rs`): the generator reads every parts file of
the kit, builds the sizing's catalogue from the rows by their data keys (`ac3_current_a`; `setting_min_a` and
`setting_max_a`; `output_current_a` and `input_current_380v_a`) and falls back to the generic ladders of the rule file for
a kind that has no row. Every picked value shows the row it came from (design report column "Table row", `design.csv`
column `source`). The factors stay in the kit's rule file `data/rules/crane-drive.rules.toml` (editable, each with a
basis); the contactor and drive factors are marked `assumed` there and are adjustable defaults, not maker values.
