# PLC, bus and radio machine modules (Factory builder D5, D7)

Done (PR for branch claude/project-thread-injek0): three Siemens modules in new `addons/plc-kit`, generic radio module in `addons/controllers` (API 2 to 3), build script, test `crates/novo-tests/tests/site_modules.rs`.
Next: more Siemens parts (S7-1500 I/O modules, PSU 1507S, ET 200SP I/O modules), then Schneider, Beckhoff families; stand-ins (`[sim] stand_in`) once S4 is on main; real radio receivers once their data sheets are read; catalogue row with requires/recommends; Siemens CPU exact RT cycle limits (not read).
