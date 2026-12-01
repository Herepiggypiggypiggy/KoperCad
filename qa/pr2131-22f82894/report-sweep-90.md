# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 1 passed, 0 failed; 16 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796141300 (unix time), source at git f705d73213.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Every command of the command field (90-sweep-commands) | Commands | 1366x768 | pass | F-001, F-002, F-003, F-004, F-005, F-006, F-007, F-008, F-009, F-010, F-011, F-012, F-013, F-014, F-015, F-016 | 16 |

## Sweeps

| Scenario | Size | Kind | Total | Ran | Unavailable | Not found | Crashed |
|---|---|---|---|---|---|---|---|
| 90-sweep-commands | 1366x768 | commands | 378 | 346 | 32 | 0 | 0 |

Per-item results are in `results.json` under `sweeps`.

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Commands | 1366x768 | after Macros: 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-01-finding-1.png |
| F-002 | S4 | Commands | 1366x768 | after Import...: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-02-finding-2.png |
| F-003 | S4 | Commands | 1366x768 | after Place symbol: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-03-finding-3.png |
| F-004 | S4 | Commands | 1366x768 | after Edit macro parameters: 9 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-04-finding-4.png |
| F-005 | S4 | Commands | 1366x768 | after Describe devices from parts: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-05-finding-5.png |
| F-006 | S4 | Commands | 1366x768 | after Numbering...: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-06-finding-6.png |
| F-007 | S4 | Commands | 1366x768 | after 3D view settings: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-07-finding-7.png |
| F-008 | S4 | Commands | 1366x768 | after Simulate fault scenarios: 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-08-finding-8.png |
| F-009 | S4 | Commands | 1366x768 | after Simulate winch scenarios: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-09-finding-9.png |
| F-010 | S4 | Commands | 1366x768 | after Icon gallery: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-10-finding-10.png |
| F-011 | S4 | Commands | 1366x768 | after What's new: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-11-finding-11.png |
| F-012 | S4 | Commands | 1366x768 | after Keyboard shortcuts: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-12-finding-12.png |
| F-013 | S4 | Commands | 1366x768 | after Placement rules (Cabinet): 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-13-finding-13.png |
| F-014 | S4 | Commands | 1366x768 | after EMC check: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-14-finding-14.png |
| F-015 | S4 | Commands | 1366x768 | after Safety functions: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-15-finding-15.png |
| F-016 | S4 | Commands | 1366x768 | after Print preview and plot sets...: 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/90-sweep-commands-1366x768-16-finding-16.png |

### F-001 S4 after Macros: 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Macros (macro.browser)`

- Expected: no new layout problem
- Saw: 'Motor feeder reversing  (46)' over 'Import...'; 'Motor feeder reversing  (46)' over 'Export pack...'

![F-001](shots/90-sweep-commands-1366x768-01-finding-1.png)

### F-002 S4 after Import...: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Import... (file.import_centre)`

- Expected: no new layout problem
- Saw: 'Help' over 'Import PLC tags'

![F-002](shots/90-sweep-commands-1366x768-02-finding-2.png)

### F-003 S4 after Place symbol: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Place symbol (tool.place)`

- Expected: no new layout problem
- Saw: 'Help' over 'Operators'

![F-003](shots/90-sweep-commands-1366x768-03-finding-3.png)

### F-004 S4 after Edit macro parameters: 9 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Edit macro parameters (macro.edit)`

- Expected: no new layout problem
- Saw: 'Maintenance socket with RCBO  (9)' over ''; 'Maintenance socket with RCBO  (9)' over 'Help'; 'Motor feeder DOL  (15)' over 'Import...'; 'Pump feeder frequency controlled  (24)' over '250'; 'Brake rectifier with DC-side switching  ...' over 'dc_current'

![F-004](shots/90-sweep-commands-1366x768-04-finding-4.png)

### F-005 S4 after Describe devices from parts: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Describe devices from parts (parts.describe)`

- Expected: no new layout problem
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-005](shots/90-sweep-commands-1366x768-05-finding-5.png)

### F-006 S4 after Numbering...: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Numbering... (edit.numbering_centre)`

- Expected: no new layout problem
- Saw: 'Help' over 'Renumber I/O'

![F-006](shots/90-sweep-commands-1366x768-06-finding-6.png)

### F-007 S4 after 3D view settings: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: 3D view settings (app.preferences_3d)`

- Expected: no new layout problem
- Saw: 'General' over ' Install from file...'

![F-007](shots/90-sweep-commands-1366x768-07-finding-7.png)

### F-008 S4 after Simulate fault scenarios: 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Simulate fault scenarios (sim.faults)`

- Expected: no new layout problem
- Saw: 'Schematic' over 'Hide'; ' Install from file...' over 'Short circuit at the pump'

![F-008](shots/90-sweep-commands-1366x768-08-finding-8.png)

### F-009 S4 after Simulate winch scenarios: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Simulate winch scenarios (sim.winches)`

- Expected: no new layout problem
- Saw: '3D' over 'Hide'

![F-009](shots/90-sweep-commands-1366x768-09-finding-9.png)

### F-010 S4 after Icon gallery: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Icon gallery (view.icon_gallery)`

- Expected: no new layout problem
- Saw: 'Undo' over 'Hide'

![F-010](shots/90-sweep-commands-1366x768-10-finding-10.png)

### F-011 S4 after What's new: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: What's new (help.whats_new)`

- Expected: no new layout problem
- Saw: 'Help' over 'Plain layout'

![F-011](shots/90-sweep-commands-1366x768-11-finding-11.png)

### F-012 S4 after Keyboard shortcuts: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Keyboard shortcuts (view.shortcuts)`

- Expected: no new layout problem
- Saw: '' over 'Close window'

![F-012](shots/90-sweep-commands-1366x768-12-finding-12.png)

### F-013 S4 after Placement rules (Cabinet): 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Placement rules (Cabinet) (cabinet.rules)`

- Expected: no new layout problem
- Saw: '✔ Keep-clear' over 'KoperCAD's default rules'

![F-013](shots/90-sweep-commands-1366x768-13-finding-13.png)

### F-014 S4 after EMC check: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: EMC check (check.emc)`

- Expected: no new layout problem
- Saw: 'Cabinet' over 'Close window'

![F-014](shots/90-sweep-commands-1366x768-14-finding-14.png)

### F-015 S4 after Safety functions: 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Safety functions (check.safety)`

- Expected: no new layout problem
- Saw: '3D' over 'Close window'

![F-015](shots/90-sweep-commands-1366x768-15-finding-15.png)

### F-016 S4 after Print preview and plot sets...: 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `90-sweep-commands` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Print preview and plot sets... (export.print_preview)`

- Expected: no new layout problem
- Saw: '50  Cable diagram' over 'Design checks as a last page'; 'Fit to page' over 'Save PDF (11 pages, with checks)'; 'Fixed' over 'Save PDF (11 pages, with checks)'

![F-016](shots/90-sweep-commands-1366x768-16-finding-16.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
