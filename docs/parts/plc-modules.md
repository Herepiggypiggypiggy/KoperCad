# PLC module rows (PLC kit, T1)

A module row is an ordinary catalogue part (`*.parts.toml`, add-on API 3 kind `parts`) with the keys below in
`data`. `crates/novo-tests/tests/plc_kit_parts.rs` loads every file in `addons/plc-kit/pack/data/parts` and refuses a
row that breaks these rules. The reader already refuses a data value without a source.

| key | meaning | needed for |
| --- | --- | --- |
| `plc_role` | `cpu`, `di`, `dq`, `ai`, `ao`, `mixed_io`, `comm`, `psu`, `coupler`, `remote_io`, `hmi`, `safety`, `accessory` (BaseUnit, front connector, rail, memory card) | all |
| `plc_family` | family id, e.g. `siemens-s7-1500` | all |
| `"plc.channels"` | channel layout in the card form, `DI16`, `DQ8`, `AI4`, `DI8 DQ8`; the letters must fit the role (a `dq` module may have relay channels, `RO8`) | di, dq, ai, ao, mixed_io, remote_io; a cpu with onboard I/O and a safety module may |
| `supply_voltage_v`, `supply_current_a` | supply the module needs, V, and the current it draws from it, A (rated, else typical, else the maximum) | with `backplane_current_a` or `backplane_power_w`, one of the three, except psu and accessory |
| `supply_current_max_a` | maximum current from that supply, A | optional |
| `backplane_current_a`, `backplane_voltage_v` | current drawn from the backplane (S7-1200 and communication processors) | see above |
| `backplane_power_w` | power drawn from the backplane bus, W (S7-1500, ET 200) | see above |
| `backplane_output_current_a`, `backplane_supply_w` | what a CPU or system supply feeds into the backplane | optional |
| `relay_coil_current_a` | current per switched relay coil, A | optional |
| `max_modules`, `max_ambient_c` | modules in the rack or station; highest ambient, horizontal mounting | optional |
| `field_supply_current_a` | current the module draws from the load supply (L+) when it has one, A | I/O roles, optional |
| `channel_current_a`, `group_current_a` | per channel and per group output current, A | dq |
| `output_voltage_v`, `output_current_a` | what a load power supply gives | psu (a system supply states `backplane_supply_w` instead) |
| `backplane_current_24v_a`, `backplane_supply_24v_a` | 24 V bus draw of a module, 24 V bus rail of a supply, A; recorded, not yet budgeted | where a system has a second rail |
| `power_loss_w` | heat in the cabinet, W | all except accessory |
| `bus_protocol`, `max_nodes` | bus a coupler or comm module serves | coupler, comm |

Rules: every value is `maker_datasheet`, `typed` or `estimated`; the row's `provenance.licence_note` names the data
sheet (title or order number, edition or date) and a link, or says the value is not read; public data only, no maker
CAD, logos or EPLAN part data; estimates are shown as "(estimate)" in the interface. A row whose layout and role
disagree (a `di` module with output channels) is refused by the test.

A row's size has its own mark beside `dimensions`: `dimensions_source = "maker_datasheet"`, `"typed"` or
`"estimated"`. Set `maker_datasheet` only for a size that was checked against the maker's document; a row without the
mark shows its size as "not confirmed". An older program skips the field, so a kit with it still installs there.

## Family profiles (T2)

A family profile is a `*.family.toml` file (add-on content kind `plc-family`, folder `data/families`), read by
`novo_plc::family::parse_family`. It says, as data, what differs between controller families: `address_style`
(`iec`, `siemens`, `rockwell`, `plain`), `tag_format` (a tag file the program writes: `csv`, `plcopen`, `tia`,
`studio5000`), `bus`, and optional `[limits]` (`max_modules_per_rack`, `coupler_max_modules`, `backplane_current_a`,
`max_bus_nodes`). A limit that is stated needs a `[sources]` line (the maker document, or `estimate: <reason>`); a limit
nobody read stays out of the file and the planning code says "no maker limit read". `plc_family` of a module row must
name a profile of the kit (`plc_kit_family` test).
