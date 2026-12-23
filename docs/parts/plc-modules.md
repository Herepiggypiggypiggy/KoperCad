# PLC module rows (PLC kit, T1)

A module row is an ordinary catalogue part (`*.parts.toml`, add-on API 3 kind `parts`) with the keys below in
`data`. `crates/novo-tests/tests/plc_kit_parts.rs` loads every file in `addons/plc-kit/pack/data/parts` and refuses a
row that breaks these rules. The reader already refuses a data value without a source.

| key | meaning | needed for |
| --- | --- | --- |
| `plc_role` | `cpu`, `di`, `dq`, `ai`, `ao`, `mixed_io`, `comm`, `psu`, `coupler`, `remote_io`, `hmi`, `safety` | all |
| `plc_family` | family id, e.g. `siemens-s7-1500` (profiles come with T2) | all |
| `"plc.channels"` | channel layout in the card form, `DI16`, `DQ8`, `AI4`, `DI8 DQ8`; the letters must fit the role | di, dq, ai, ao, mixed_io, remote_io |
| `supply_voltage_v` | supply the module needs, V | all except psu |
| `supply_current_a` | current drawn from that supply, A | all except psu |
| `field_supply_current_a` | current the module draws from the load supply (L+) when it has one, A | I/O roles, optional |
| `channel_current_a`, `group_current_a` | per channel and per group output current, A | dq |
| `output_voltage_v`, `output_current_a` | what a power supply gives | psu |
| `power_loss_w` | heat in the cabinet, W | all |
| `bus_protocol`, `max_nodes` | bus a coupler or comm module serves | coupler, comm |

Rules: every value is `maker_datasheet`, `typed` or `estimated`; the row's `provenance.licence_note` names the data
sheet (title or order number, edition or date) and a link, or says the value is not read; public data only, no maker
CAD, logos or EPLAN part data; estimates are shown as "(estimate)" in the interface. A row whose layout and role
disagree (a `di` module with output channels) is refused by the test.

## Family profiles (T2)

A family profile is a `*.family.toml` file (add-on content kind `plc-family`, folder `data/families`), read by
`novo_plc::family::parse_family`. It says, as data, what differs between controller families: `address_style`
(`iec`, `siemens`, `rockwell`, `plain`), `tag_format` (a tag file the program writes: `csv`, `plcopen`, `tia`,
`studio5000`), `bus`, and optional `[limits]` (`max_modules_per_rack`, `coupler_max_modules`, `backplane_current_a`,
`max_bus_nodes`). A limit that is stated needs a `[sources]` line (the maker document, or `estimate: <reason>`); a limit
nobody read stays out of the file and the planning code says "no maker limit read". `plc_family` of a module row must
name a profile of the kit (`plc_kit_family` test).
