# Lane 4A-4: split the Workbench

Scope: `crates/novo-app/src/app/workbench.rs` (2,388 lines: the `Workbench` struct with ~75 fields, its `Default`, and an `impl NovoApp` of input and command handling). No behaviour change.

Done (PR 1): the `impl NovoApp` and the command tables move to `app/workbench/`, `wb.<field>` paths unchanged.
- `workbench.rs`: `Drawer`, `Workbench` struct, `with_recent`, `Default`, module list.
- `workbench/command_table.rs`: `EDITOR_KEYS`, `APP_COMMANDS`, `app_runs`.
- `workbench/accessors.rs`: selection, place, command context.
- `workbench/key_commands.rs`: key focus, key claims, escape, key commands.
- `workbench/run_command.rs`: `run_command`.
- `workbench/targets.rs`: select all, `run_target`, new page, editor access.
- `workbench/field.rs`: command field, `sources`.
- `workbench/frame.rs`: `changed_outside_canvas`, jump, marks, Space pan.

Next (open): group the ~75 fields into sub-structs per window family. It touches about 2,600 `wb.` uses in 229 files, so it needs a quiet moment between the leaf-area moves (4B) and is best done as a scripted rename per group, one PR per group.
