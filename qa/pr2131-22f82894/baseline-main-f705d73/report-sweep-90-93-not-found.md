# KoperCAD QA run

Platform linux, window sizes 1366x768. 4 run(s): 3 passed, 1 failed; 105 finding(s) (93 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796135976 (unix time), source at git f705d73213.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Lesson walk: cooling-advice (sweep, headline, options, add, check) (207-learn-cooling-advice) | Learn | 1366x768 | pass | - | 9 |
| Cooling advice: sweep vent and fan places, show the best few, add one to Vents and fans (85-cooling-advice) | Heat | 1366x768 | pass | - | 7 |
| Every command of the command field (90-sweep-commands) | Commands | 1366x768 | fail | F-001, F-002, F-003, F-004, F-005, F-006, F-007, F-008, F-009, F-010, F-011, F-012, F-013, F-014, F-015, F-016, F-017, F-018, F-019, F-020, F-021, F-022, F-023, F-024, F-025, F-026, F-027, F-028, F-029, F-030, F-031, F-032, F-033, F-034, F-035, F-036, F-037, F-038, F-039, F-040, F-041, F-042, F-043, F-044, F-045, F-046, F-047, F-048, F-049, F-050, F-051, F-052, F-053, F-054, F-055, F-056, F-057, F-058, F-059, F-060, F-061, F-062, F-063, F-064, F-065, F-066, F-067, F-068, F-069, F-070, F-071, F-072, F-073, F-074, F-075, F-076, F-077, F-078, F-079, F-080, F-081, F-082, F-083, F-084, F-085, F-086, F-087, F-088, F-089, F-090, F-091, F-092, F-093, F-094, F-095, F-096, F-097, F-098, F-099, F-100, F-101, F-102, F-103, F-104, F-105 | 105 |
| Every shipped lesson opens (91-sweep-lessons) | Learn | 1366x768 | pass | - | 0 |

## Sweeps

| Scenario | Size | Kind | Total | Ran | Unavailable | Not found | Crashed |
|---|---|---|---|---|---|---|---|
| 90-sweep-commands | 1366x768 | commands | 378 | 253 | 32 | 93 | 0 |
| 91-sweep-lessons | 1366x768 | lessons | 66 | 66 | 0 | 0 | 0 |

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
| F-013 | S3 | Commands | 1366x768 | Grid and snap is not found by its own name in the command field | shots/90-sweep-commands-1366x768-13-finding-13.png |
| F-014 | S3 | Commands | 1366x768 | EMC view on the plate (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-14-finding-14.png |
| F-015 | S3 | Commands | 1366x768 | Placement rules (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-15-finding-15.png |
| F-016 | S3 | Commands | 1366x768 | Plate setup (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-16-finding-16.png |
| F-017 | S3 | Commands | 1366x768 | Rail and duct cut list (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-17-finding-17.png |
| F-018 | S3 | Commands | 1366x768 | Rails and ducts (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-18-finding-18.png |
| F-019 | S3 | Commands | 1366x768 | Auto-reconfigure (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-19-finding-19.png |
| F-020 | S3 | Commands | 1366x768 | Autoplace on rail (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-20-finding-20.png |
| F-021 | S3 | Commands | 1366x768 | Auto rails (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-21-finding-21.png |
| F-022 | S3 | Commands | 1366x768 | Auto ducts (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-22-finding-22.png |
| F-023 | S3 | Commands | 1366x768 | Autogroup devices on rails (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-23-finding-23.png |
| F-024 | S3 | Commands | 1366x768 | Autogroup by wiring (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-24-finding-24.png |
| F-025 | S3 | Commands | 1366x768 | Autogroup by heat (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-25-finding-25.png |
| F-026 | S3 | Commands | 1366x768 | Autogroup by wiring and heat (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-26-finding-26.png |
| F-027 | S3 | Commands | 1366x768 | Close up the gaps on rails (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-27-finding-27.png |
| F-028 | S3 | Commands | 1366x768 | Even gaps on rails (Cabinet) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-28-finding-28.png |
| F-029 | S3 | Commands | 1366x768 | Cabinet surfaces is not found by its own name in the command field | shots/90-sweep-commands-1366x768-29-finding-29.png |
| F-030 | S3 | Commands | 1366x768 | Table of contents is not found by its own name in the command field | shots/90-sweep-commands-1366x768-30-finding-30.png |
| F-031 | S3 | Commands | 1366x768 | Bill of materials is not found by its own name in the command field | shots/90-sweep-commands-1366x768-31-finding-31.png |
| F-032 | S3 | Commands | 1366x768 | Device list is not found by its own name in the command field | shots/90-sweep-commands-1366x768-32-finding-32.png |
| F-033 | S3 | Commands | 1366x768 | Wire list is not found by its own name in the command field | shots/90-sweep-commands-1366x768-33-finding-33.png |
| F-034 | S3 | Commands | 1366x768 | Terminal diagram is not found by its own name in the command field | shots/90-sweep-commands-1366x768-34-finding-34.png |
| F-035 | S3 | Commands | 1366x768 | Cable diagram is not found by its own name in the command field | shots/90-sweep-commands-1366x768-35-finding-35.png |
| F-036 | S3 | Commands | 1366x768 | Cut list is not found by its own name in the command field | shots/90-sweep-commands-1366x768-36-finding-36.png |
| F-037 | S3 | Commands | 1366x768 | Labels is not found by its own name in the command field | shots/90-sweep-commands-1366x768-37-finding-37.png |
| F-038 | S3 | Commands | 1366x768 | Wire production is not found by its own name in the command field | shots/90-sweep-commands-1366x768-38-finding-38.png |
| F-039 | S3 | Commands | 1366x768 | I/O list is not found by its own name in the command field | shots/90-sweep-commands-1366x768-39-finding-39.png |
| F-040 | S3 | Commands | 1366x768 | Cable schedule is not found by its own name in the command field | shots/90-sweep-commands-1366x768-40-finding-40.png |
| F-041 | S3 | Commands | 1366x768 | Add report as drawing page is not found by its own name in the command field | shots/90-sweep-commands-1366x768-41-finding-41.png |
| F-042 | S3 | Commands | 1366x768 | Problems is not found by its own name in the command field | shots/90-sweep-commands-1366x768-42-finding-42.png |
| F-043 | S3 | Commands | 1366x768 | Review notes is not found by its own name in the command field | shots/90-sweep-commands-1366x768-43-finding-43.png |
| F-044 | S3 | Commands | 1366x768 | Add review note is not found by its own name in the command field | shots/90-sweep-commands-1366x768-44-finding-44.png |
| F-045 | S3 | Commands | 1366x768 | Next open review note is not found by its own name in the command field | shots/90-sweep-commands-1366x768-45-finding-45.png |
| F-046 | S3 | Commands | 1366x768 | EMC check is not found by its own name in the command field | shots/90-sweep-commands-1366x768-46-finding-46.png |
| F-047 | S3 | Commands | 1366x768 | Standards check is not found by its own name in the command field | shots/90-sweep-commands-1366x768-47-finding-47.png |
| F-048 | S3 | Commands | 1366x768 | Calculations is not found by its own name in the command field | shots/90-sweep-commands-1366x768-48-finding-48.png |
| F-049 | S3 | Commands | 1366x768 | Electrical inputs is not found by its own name in the command field | shots/90-sweep-commands-1366x768-49-finding-49.png |
| F-050 | S3 | Commands | 1366x768 | Safety functions is not found by its own name in the command field | shots/90-sweep-commands-1366x768-50-finding-50.png |
| F-051 | S3 | Commands | 1366x768 | Next problem is not found by its own name in the command field | shots/90-sweep-commands-1366x768-51-finding-51.png |
| F-052 | S3 | Commands | 1366x768 | Previous problem is not found by its own name in the command field | shots/90-sweep-commands-1366x768-52-finding-52.png |
| F-053 | S3 | Commands | 1366x768 | Export this page as DXF is not found by its own name in the command field | shots/90-sweep-commands-1366x768-53-finding-53.png |
| F-054 | S3 | Commands | 1366x768 | Export all pages as DXF is not found by its own name in the command field | shots/90-sweep-commands-1366x768-54-finding-54.png |
| F-055 | S3 | Commands | 1366x768 | Export the cabinet as STEP is not found by its own name in the command field | shots/90-sweep-commands-1366x768-55-finding-55.png |
| F-056 | S3 | Commands | 1366x768 | Export the plant as AutomationML is not found by its own name in the command field | shots/90-sweep-commands-1366x768-56-finding-56.png |
| F-057 | S3 | Commands | 1366x768 | Export EPLAN project (PXF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-57-finding-57.png |
| F-058 | S3 | Commands | 1366x768 | Export... is not found by its own name in the command field | shots/90-sweep-commands-1366x768-58-finding-58.png |
| F-059 | S3 | Commands | 1366x768 | Export PDF is not found by its own name in the command field | shots/90-sweep-commands-1366x768-59-finding-59.png |
| F-060 | S3 | Commands | 1366x768 | Print preview and plot sets... is not found by its own name in the command field | shots/90-sweep-commands-1366x768-60-finding-60.png |
| F-061 | S3 | Commands | 1366x768 | Export PDF with options... is not found by its own name in the command field | shots/90-sweep-commands-1366x768-61-finding-61.png |
| F-062 | S3 | Commands | 1366x768 | Export this page as PDF is not found by its own name in the command field | shots/90-sweep-commands-1366x768-62-finding-62.png |
| F-063 | S3 | Commands | 1366x768 | Export report (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-63-finding-63.png |
| F-064 | S3 | Commands | 1366x768 | Export change report is not found by its own name in the command field | shots/90-sweep-commands-1366x768-64-finding-64.png |
| F-065 | S3 | Commands | 1366x768 | Export commissioning report is not found by its own name in the command field | shots/90-sweep-commands-1366x768-65-finding-65.png |
| F-066 | S3 | Commands | 1366x768 | Export punch list (open items) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-66-finding-66.png |
| F-067 | S3 | Commands | 1366x768 | Export standards compliance report is not found by its own name in the command field | shots/90-sweep-commands-1366x768-67-finding-67.png |
| F-068 | S3 | Commands | 1366x768 | Export standards compliance report (Excel) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-68-finding-68.png |
| F-069 | S3 | Commands | 1366x768 | Export plate drawing is not found by its own name in the command field | shots/90-sweep-commands-1366x768-69-finding-69.png |
| F-070 | S3 | Commands | 1366x768 | Export hand drilling plan is not found by its own name in the command field | shots/90-sweep-commands-1366x768-70-finding-70.png |
| F-071 | S3 | Commands | 1366x768 | Export heat result for ParaView is not found by its own name in the command field | shots/90-sweep-commands-1366x768-71-finding-71.png |
| F-072 | S3 | Commands | 1366x768 | Open heat result in ParaView is not found by its own name in the command field | shots/90-sweep-commands-1366x768-72-finding-72.png |
| F-073 | S3 | Commands | 1366x768 | Export plate drawing as DXF is not found by its own name in the command field | shots/90-sweep-commands-1366x768-73-finding-73.png |
| F-074 | S3 | Commands | 1366x768 | Export bill of materials is not found by its own name in the command field | shots/90-sweep-commands-1366x768-74-finding-74.png |
| F-075 | S3 | Commands | 1366x768 | Export all reports to Excel is not found by its own name in the command field | shots/90-sweep-commands-1366x768-75-finding-75.png |
| F-076 | S3 | Commands | 1366x768 | Export for bulk edit (.xlsx) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-76-finding-76.png |
| F-077 | S3 | Commands | 1366x768 | Export wire cut list (CSV) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-77-finding-77.png |
| F-078 | S3 | Commands | 1366x768 | Export wire production (.xlsx) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-78-finding-78.png |
| F-079 | S3 | Commands | 1366x768 | Export wiring plan as DXF is not found by its own name in the command field | shots/90-sweep-commands-1366x768-79-finding-79.png |
| F-080 | S3 | Commands | 1366x768 | Bench output... is not found by its own name in the command field | shots/90-sweep-commands-1366x768-80-finding-80.png |
| F-081 | S3 | Commands | 1366x768 | Build mode... is not found by its own name in the command field | shots/90-sweep-commands-1366x768-81-finding-81.png |
| F-082 | S3 | Commands | 1366x768 | Report designer... is not found by its own name in the command field | shots/90-sweep-commands-1366x768-82-finding-82.png |
| F-083 | S3 | Commands | 1366x768 | Export bench cut list (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-83-finding-83.png |
| F-084 | S3 | Commands | 1366x768 | Export ferrule table (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-84-finding-84.png |
| F-085 | S3 | Commands | 1366x768 | Export label sheets (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-85-finding-85.png |
| F-086 | S3 | Commands | 1366x768 | Add wire production page is not found by its own name in the command field | shots/90-sweep-commands-1366x768-86-finding-86.png |
| F-087 | S3 | Commands | 1366x768 | Export assembly checklist (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-87-finding-87.png |
| F-088 | S3 | Commands | 1366x768 | Export handover package (folder) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-88-finding-88.png |
| F-089 | S3 | Commands | 1366x768 | Export work cards (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-89-finding-89.png |
| F-090 | S3 | Commands | 1366x768 | Export the Wire-it list (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-90-finding-90.png |
| F-091 | S3 | Commands | 1366x768 | Export workshop pack (folder) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-91-finding-91.png |
| F-092 | S3 | Commands | 1366x768 | Export print scale check (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-92-finding-92.png |
| F-093 | S3 | Commands | 1366x768 | Export bench packet (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-93-finding-93.png |
| F-094 | S3 | Commands | 1366x768 | Export kitting list (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-94-finding-94.png |
| F-095 | S3 | Commands | 1366x768 | Export safety function sheets (PDF) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-95-finding-95.png |
| F-096 | S3 | Commands | 1366x768 | Export PDF of a variant is not found by its own name in the command field | shots/90-sweep-commands-1366x768-96-finding-96.png |
| F-097 | S3 | Commands | 1366x768 | Export the spec sheet (.xlsx) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-97-finding-97.png |
| F-098 | S3 | Commands | 1366x768 | Export for bulk edit (CSV files) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-98-finding-98.png |
| F-099 | S3 | Commands | 1366x768 | Import I/O list (pages from a signal list) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-99-finding-99.png |
| F-100 | S3 | Commands | 1366x768 | Import PLC tags is not found by its own name in the command field | shots/90-sweep-commands-1366x768-100-finding-100.png |
| F-101 | S3 | Commands | 1366x768 | Export PLC I/O list (CSV) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-101-finding-101.png |
| F-102 | S3 | Commands | 1366x768 | Export PLC tags (PLCopen XML) is not found by its own name in the command field | shots/90-sweep-commands-1366x768-102-finding-102.png |
| F-103 | S3 | Commands | 1366x768 | Export PLC tags for TIA Portal is not found by its own name in the command field | shots/90-sweep-commands-1366x768-103-finding-103.png |
| F-104 | S3 | Commands | 1366x768 | Export PLC tags for Studio 5000 is not found by its own name in the command field | shots/90-sweep-commands-1366x768-104-finding-104.png |
| F-105 | S3 | Commands | 1366x768 | Export PLC address plan is not found by its own name in the command field | shots/90-sweep-commands-1366x768-105-finding-105.png |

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

### F-013 S3 Grid and snap is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Grid and snap (view.grid)`

- Expected: typing the label lists the command
- Saw: no row starting with `Grid and snap` after typing it (view.grid)

![F-013](shots/90-sweep-commands-1366x768-13-finding-13.png)

### F-014 S3 EMC view on the plate (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: EMC view on the plate (Cabinet) (cabinet.emc)`

- Expected: typing the label lists the command
- Saw: no row starting with `EMC view on the plate (Cabinet)` after typing it (cabinet.emc)

![F-014](shots/90-sweep-commands-1366x768-14-finding-14.png)

### F-015 S3 Placement rules (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Placement rules (Cabinet) (cabinet.rules)`

- Expected: typing the label lists the command
- Saw: no row starting with `Placement rules (Cabinet)` after typing it (cabinet.rules)

![F-015](shots/90-sweep-commands-1366x768-15-finding-15.png)

### F-016 S3 Plate setup (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Plate setup (Cabinet) (cabinet.plate)`

- Expected: typing the label lists the command
- Saw: no row starting with `Plate setup (Cabinet)` after typing it (cabinet.plate)

![F-016](shots/90-sweep-commands-1366x768-16-finding-16.png)

### F-017 S3 Rail and duct cut list (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Rail and duct cut list (Cabinet) (cabinet.cutlist)`

- Expected: typing the label lists the command
- Saw: no row starting with `Rail and duct cut list (Cabinet)` after typing it (cabinet.cutlist)

![F-017](shots/90-sweep-commands-1366x768-17-finding-17.png)

### F-018 S3 Rails and ducts (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Rails and ducts (Cabinet) (cabinet.rails)`

- Expected: typing the label lists the command
- Saw: no row starting with `Rails and ducts (Cabinet)` after typing it (cabinet.rails)

![F-018](shots/90-sweep-commands-1366x768-18-finding-18.png)

### F-019 S3 Auto-reconfigure (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Auto-reconfigure (Cabinet) (cabinet.arrange_all)`

- Expected: typing the label lists the command
- Saw: no row starting with `Auto-reconfigure (Cabinet)` after typing it (cabinet.arrange_all)

![F-019](shots/90-sweep-commands-1366x768-19-finding-19.png)

### F-020 S3 Autoplace on rail (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Autoplace on rail (Cabinet) (cabinet.arrange_onto_rail)`

- Expected: typing the label lists the command
- Saw: no row starting with `Autoplace on rail (Cabinet)` after typing it (cabinet.arrange_onto_rail)

![F-020](shots/90-sweep-commands-1366x768-20-finding-20.png)

### F-021 S3 Auto rails (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Auto rails (Cabinet) (cabinet.arrange_rails)`

- Expected: typing the label lists the command
- Saw: no row starting with `Auto rails (Cabinet)` after typing it (cabinet.arrange_rails)

![F-021](shots/90-sweep-commands-1366x768-21-finding-21.png)

### F-022 S3 Auto ducts (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Auto ducts (Cabinet) (cabinet.arrange_ducts)`

- Expected: typing the label lists the command
- Saw: no row starting with `Auto ducts (Cabinet)` after typing it (cabinet.arrange_ducts)

![F-022](shots/90-sweep-commands-1366x768-22-finding-22.png)

### F-023 S3 Autogroup devices on rails (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Autogroup devices on rails (Cabinet) (cabinet.arrange_group)`

- Expected: typing the label lists the command
- Saw: no row starting with `Autogroup devices on rails (Cabinet)` after typing it (cabinet.arrange_group)

![F-023](shots/90-sweep-commands-1366x768-23-finding-23.png)

### F-024 S3 Autogroup by wiring (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Autogroup by wiring (Cabinet) (cabinet.arrange_group_wiring)`

- Expected: typing the label lists the command
- Saw: no row starting with `Autogroup by wiring (Cabinet)` after typing it (cabinet.arrange_group_wiring)

![F-024](shots/90-sweep-commands-1366x768-24-finding-24.png)

### F-025 S3 Autogroup by heat (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Autogroup by heat (Cabinet) (cabinet.arrange_group_heat)`

- Expected: typing the label lists the command
- Saw: no row starting with `Autogroup by heat (Cabinet)` after typing it (cabinet.arrange_group_heat)

![F-025](shots/90-sweep-commands-1366x768-25-finding-25.png)

### F-026 S3 Autogroup by wiring and heat (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Autogroup by wiring and heat (Cabinet) (cabinet.arrange_group_both)`

- Expected: typing the label lists the command
- Saw: no row starting with `Autogroup by wiring and heat (Cabinet)` after typing it (cabinet.arrange_group_both)

![F-026](shots/90-sweep-commands-1366x768-26-finding-26.png)

### F-027 S3 Close up the gaps on rails (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Close up the gaps on rails (Cabinet) (cabinet.arrange_tight)`

- Expected: typing the label lists the command
- Saw: no row starting with `Close up the gaps on rails (Cabinet)` after typing it (cabinet.arrange_tight)

![F-027](shots/90-sweep-commands-1366x768-27-finding-27.png)

### F-028 S3 Even gaps on rails (Cabinet) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Even gaps on rails (Cabinet) (cabinet.arrange_even)`

- Expected: typing the label lists the command
- Saw: no row starting with `Even gaps on rails (Cabinet)` after typing it (cabinet.arrange_even)

![F-028](shots/90-sweep-commands-1366x768-28-finding-28.png)

### F-029 S3 Cabinet surfaces is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Cabinet surfaces (cabinet.surface)`

- Expected: typing the label lists the command
- Saw: no row starting with `Cabinet surfaces` after typing it (cabinet.surface)

![F-029](shots/90-sweep-commands-1366x768-29-finding-29.png)

### F-030 S3 Table of contents is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Table of contents (report.toc)`

- Expected: typing the label lists the command
- Saw: no row starting with `Table of contents` after typing it (report.toc)

![F-030](shots/90-sweep-commands-1366x768-30-finding-30.png)

### F-031 S3 Bill of materials is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Bill of materials (report.bom)`

- Expected: typing the label lists the command
- Saw: no row starting with `Bill of materials` after typing it (report.bom)

![F-031](shots/90-sweep-commands-1366x768-31-finding-31.png)

### F-032 S3 Device list is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Device list (report.devices)`

- Expected: typing the label lists the command
- Saw: no row starting with `Device list` after typing it (report.devices)

![F-032](shots/90-sweep-commands-1366x768-32-finding-32.png)

### F-033 S3 Wire list is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Wire list (report.wires)`

- Expected: typing the label lists the command
- Saw: no row starting with `Wire list` after typing it (report.wires)

![F-033](shots/90-sweep-commands-1366x768-33-finding-33.png)

### F-034 S3 Terminal diagram is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Terminal diagram (report.terminals)`

- Expected: typing the label lists the command
- Saw: no row starting with `Terminal diagram` after typing it (report.terminals)

![F-034](shots/90-sweep-commands-1366x768-34-finding-34.png)

### F-035 S3 Cable diagram is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Cable diagram (report.cables)`

- Expected: typing the label lists the command
- Saw: no row starting with `Cable diagram` after typing it (report.cables)

![F-035](shots/90-sweep-commands-1366x768-35-finding-35.png)

### F-036 S3 Cut list is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Cut list (report.cutlist)`

- Expected: typing the label lists the command
- Saw: no row starting with `Cut list` after typing it (report.cutlist)

![F-036](shots/90-sweep-commands-1366x768-36-finding-36.png)

### F-037 S3 Labels is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Labels (report.labels)`

- Expected: typing the label lists the command
- Saw: no row starting with `Labels` after typing it (report.labels)

![F-037](shots/90-sweep-commands-1366x768-37-finding-37.png)

### F-038 S3 Wire production is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Wire production (report.wirecut)`

- Expected: typing the label lists the command
- Saw: no row starting with `Wire production` after typing it (report.wirecut)

![F-038](shots/90-sweep-commands-1366x768-38-finding-38.png)

### F-039 S3 I/O list is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: I/O list (report.io)`

- Expected: typing the label lists the command
- Saw: no row starting with `I/O list` after typing it (report.io)

![F-039](shots/90-sweep-commands-1366x768-39-finding-39.png)

### F-040 S3 Cable schedule is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Cable schedule (report.cable_schedule)`

- Expected: typing the label lists the command
- Saw: no row starting with `Cable schedule` after typing it (report.cable_schedule)

![F-040](shots/90-sweep-commands-1366x768-40-finding-40.png)

### F-041 S3 Add report as drawing page is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Add report as drawing page (report.add_page)`

- Expected: typing the label lists the command
- Saw: no row starting with `Add report as drawing page` after typing it (report.add_page)

![F-041](shots/90-sweep-commands-1366x768-41-finding-41.png)

### F-042 S3 Problems is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Problems (check.problems)`

- Expected: typing the label lists the command
- Saw: no row starting with `Problems` after typing it (check.problems)

![F-042](shots/90-sweep-commands-1366x768-42-finding-42.png)

### F-043 S3 Review notes is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Review notes (notes.panel)`

- Expected: typing the label lists the command
- Saw: no row starting with `Review notes` after typing it (notes.panel)

![F-043](shots/90-sweep-commands-1366x768-43-finding-43.png)

### F-044 S3 Add review note is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Add review note (notes.add)`

- Expected: typing the label lists the command
- Saw: no row starting with `Add review note` after typing it (notes.add)

![F-044](shots/90-sweep-commands-1366x768-44-finding-44.png)

### F-045 S3 Next open review note is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Next open review note (notes.next)`

- Expected: typing the label lists the command
- Saw: no row starting with `Next open review note` after typing it (notes.next)

![F-045](shots/90-sweep-commands-1366x768-45-finding-45.png)

### F-046 S3 EMC check is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: EMC check (check.emc)`

- Expected: typing the label lists the command
- Saw: no row starting with `EMC check` after typing it (check.emc)

![F-046](shots/90-sweep-commands-1366x768-46-finding-46.png)

### F-047 S3 Standards check is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Standards check (check.standards)`

- Expected: typing the label lists the command
- Saw: no row starting with `Standards check` after typing it (check.standards)

![F-047](shots/90-sweep-commands-1366x768-47-finding-47.png)

### F-048 S3 Calculations is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Calculations (check.calculations)`

- Expected: typing the label lists the command
- Saw: no row starting with `Calculations` after typing it (check.calculations)

![F-048](shots/90-sweep-commands-1366x768-48-finding-48.png)

### F-049 S3 Electrical inputs is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Electrical inputs (check.electrical_inputs)`

- Expected: typing the label lists the command
- Saw: no row starting with `Electrical inputs` after typing it (check.electrical_inputs)

![F-049](shots/90-sweep-commands-1366x768-49-finding-49.png)

### F-050 S3 Safety functions is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Safety functions (check.safety)`

- Expected: typing the label lists the command
- Saw: no row starting with `Safety functions` after typing it (check.safety)

![F-050](shots/90-sweep-commands-1366x768-50-finding-50.png)

### F-051 S3 Next problem is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Next problem (check.next_problem)`

- Expected: typing the label lists the command
- Saw: no row starting with `Next problem` after typing it (check.next_problem)

![F-051](shots/90-sweep-commands-1366x768-51-finding-51.png)

### F-052 S3 Previous problem is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Previous problem (check.previous_problem)`

- Expected: typing the label lists the command
- Saw: no row starting with `Previous problem` after typing it (check.previous_problem)

![F-052](shots/90-sweep-commands-1366x768-52-finding-52.png)

### F-053 S3 Export this page as DXF is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export this page as DXF (export.dxf_page)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export this page as DXF` after typing it (export.dxf_page)

![F-053](shots/90-sweep-commands-1366x768-53-finding-53.png)

### F-054 S3 Export all pages as DXF is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export all pages as DXF (export.dxf_all)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export all pages as DXF` after typing it (export.dxf_all)

![F-054](shots/90-sweep-commands-1366x768-54-finding-54.png)

### F-055 S3 Export the cabinet as STEP is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export the cabinet as STEP (export.step)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export the cabinet as STEP` after typing it (export.step)

![F-055](shots/90-sweep-commands-1366x768-55-finding-55.png)

### F-056 S3 Export the plant as AutomationML is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export the plant as AutomationML (export.aml)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export the plant as AutomationML` after typing it (export.aml)

![F-056](shots/90-sweep-commands-1366x768-56-finding-56.png)

### F-057 S3 Export EPLAN project (PXF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export EPLAN project (PXF) (export.eplan)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export EPLAN project (PXF)` after typing it (export.eplan)

![F-057](shots/90-sweep-commands-1366x768-57-finding-57.png)

### F-058 S3 Export... is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export... (file.export_centre)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export...` after typing it (file.export_centre)

![F-058](shots/90-sweep-commands-1366x768-58-finding-58.png)

### F-059 S3 Export PDF is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PDF (export.pdf)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PDF` after typing it (export.pdf)

![F-059](shots/90-sweep-commands-1366x768-59-finding-59.png)

### F-060 S3 Print preview and plot sets... is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Print preview and plot sets... (export.print_preview)`

- Expected: typing the label lists the command
- Saw: no row starting with `Print preview and plot sets...` after typing it (export.print_preview)

![F-060](shots/90-sweep-commands-1366x768-60-finding-60.png)

### F-061 S3 Export PDF with options... is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PDF with options... (export.pdf_options)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PDF with options...` after typing it (export.pdf_options)

![F-061](shots/90-sweep-commands-1366x768-61-finding-61.png)

### F-062 S3 Export this page as PDF is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export this page as PDF (export.pdf_page)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export this page as PDF` after typing it (export.pdf_page)

![F-062](shots/90-sweep-commands-1366x768-62-finding-62.png)

### F-063 S3 Export report (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export report (PDF) (export.report_pdf)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export report (PDF)` after typing it (export.report_pdf)

![F-063](shots/90-sweep-commands-1366x768-63-finding-63.png)

### F-064 S3 Export change report is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export change report (export.change_report)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export change report` after typing it (export.change_report)

![F-064](shots/90-sweep-commands-1366x768-64-finding-64.png)

### F-065 S3 Export commissioning report is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export commissioning report (export.commissioning)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export commissioning report` after typing it (export.commissioning)

![F-065](shots/90-sweep-commands-1366x768-65-finding-65.png)

### F-066 S3 Export punch list (open items) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export punch list (open items) (export.punch_list)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export punch list (open items)` after typing it (export.punch_list)

![F-066](shots/90-sweep-commands-1366x768-66-finding-66.png)

### F-067 S3 Export standards compliance report is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export standards compliance report (export.standards_report)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export standards compliance report` after typing it (export.standards_report)

![F-067](shots/90-sweep-commands-1366x768-67-finding-67.png)

### F-068 S3 Export standards compliance report (Excel) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export standards compliance report (Excel) (export.standards_xlsx)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export standards compliance report (Excel)` after typing it (export.standards_xlsx)

![F-068](shots/90-sweep-commands-1366x768-68-finding-68.png)

### F-069 S3 Export plate drawing is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export plate drawing (export.plate)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export plate drawing` after typing it (export.plate)

![F-069](shots/90-sweep-commands-1366x768-69-finding-69.png)

### F-070 S3 Export hand drilling plan is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export hand drilling plan (export.drill_plan)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export hand drilling plan` after typing it (export.drill_plan)

![F-070](shots/90-sweep-commands-1366x768-70-finding-70.png)

### F-071 S3 Export heat result for ParaView is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export heat result for ParaView (heat.export_vtk)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export heat result for ParaView` after typing it (heat.export_vtk)

![F-071](shots/90-sweep-commands-1366x768-71-finding-71.png)

### F-072 S3 Open heat result in ParaView is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Open heat result in ParaView (heat.open_paraview)`

- Expected: typing the label lists the command
- Saw: no row starting with `Open heat result in ParaView` after typing it (heat.open_paraview)

![F-072](shots/90-sweep-commands-1366x768-72-finding-72.png)

### F-073 S3 Export plate drawing as DXF is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export plate drawing as DXF (export.plate_dxf)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export plate drawing as DXF` after typing it (export.plate_dxf)

![F-073](shots/90-sweep-commands-1366x768-73-finding-73.png)

### F-074 S3 Export bill of materials is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export bill of materials (export.bom)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export bill of materials` after typing it (export.bom)

![F-074](shots/90-sweep-commands-1366x768-74-finding-74.png)

### F-075 S3 Export all reports to Excel is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export all reports to Excel (export.reports)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export all reports to Excel` after typing it (export.reports)

![F-075](shots/90-sweep-commands-1366x768-75-finding-75.png)

### F-076 S3 Export for bulk edit (.xlsx) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export for bulk edit (.xlsx) (export.sheets)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export for bulk edit (.xlsx)` after typing it (export.sheets)

![F-076](shots/90-sweep-commands-1366x768-76-finding-76.png)

### F-077 S3 Export wire cut list (CSV) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export wire cut list (CSV) (export.wirecut)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export wire cut list (CSV)` after typing it (export.wirecut)

![F-077](shots/90-sweep-commands-1366x768-77-finding-77.png)

### F-078 S3 Export wire production (.xlsx) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export wire production (.xlsx) (export.wirecut_xlsx)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export wire production (.xlsx)` after typing it (export.wirecut_xlsx)

![F-078](shots/90-sweep-commands-1366x768-78-finding-78.png)

### F-079 S3 Export wiring plan as DXF is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export wiring plan as DXF (export.wiring_dxf)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export wiring plan as DXF` after typing it (export.wiring_dxf)

![F-079](shots/90-sweep-commands-1366x768-79-finding-79.png)

### F-080 S3 Bench output... is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Bench output... (view.bench)`

- Expected: typing the label lists the command
- Saw: no row starting with `Bench output...` after typing it (view.bench)

![F-080](shots/90-sweep-commands-1366x768-80-finding-80.png)

### F-081 S3 Build mode... is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Build mode... (view.build)`

- Expected: typing the label lists the command
- Saw: no row starting with `Build mode...` after typing it (view.build)

![F-081](shots/90-sweep-commands-1366x768-81-finding-81.png)

### F-082 S3 Report designer... is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Report designer... (report.designer)`

- Expected: typing the label lists the command
- Saw: no row starting with `Report designer...` after typing it (report.designer)

![F-082](shots/90-sweep-commands-1366x768-82-finding-82.png)

### F-083 S3 Export bench cut list (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export bench cut list (PDF) (export.bench_cut)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export bench cut list (PDF)` after typing it (export.bench_cut)

![F-083](shots/90-sweep-commands-1366x768-83-finding-83.png)

### F-084 S3 Export ferrule table (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export ferrule table (PDF) (export.ferrules)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export ferrule table (PDF)` after typing it (export.ferrules)

![F-084](shots/90-sweep-commands-1366x768-84-finding-84.png)

### F-085 S3 Export label sheets (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export label sheets (PDF) (export.labels)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export label sheets (PDF)` after typing it (export.labels)

![F-085](shots/90-sweep-commands-1366x768-85-finding-85.png)

### F-086 S3 Add wire production page is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Add wire production page (export.wirecut_page)`

- Expected: typing the label lists the command
- Saw: no row starting with `Add wire production page` after typing it (export.wirecut_page)

![F-086](shots/90-sweep-commands-1366x768-86-finding-86.png)

### F-087 S3 Export assembly checklist (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export assembly checklist (PDF) (export.assembly)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export assembly checklist (PDF)` after typing it (export.assembly)

![F-087](shots/90-sweep-commands-1366x768-87-finding-87.png)

### F-088 S3 Export handover package (folder) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export handover package (folder) (export.handover)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export handover package (folder)` after typing it (export.handover)

![F-088](shots/90-sweep-commands-1366x768-88-finding-88.png)

### F-089 S3 Export work cards (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export work cards (PDF) (export.workpack)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export work cards (PDF)` after typing it (export.workpack)

![F-089](shots/90-sweep-commands-1366x768-89-finding-89.png)

### F-090 S3 Export the Wire-it list (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export the Wire-it list (PDF) (export.wireit)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export the Wire-it list (PDF)` after typing it (export.wireit)

![F-090](shots/90-sweep-commands-1366x768-90-finding-90.png)

### F-091 S3 Export workshop pack (folder) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export workshop pack (folder) (export.workshop)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export workshop pack (folder)` after typing it (export.workshop)

![F-091](shots/90-sweep-commands-1366x768-91-finding-91.png)

### F-092 S3 Export print scale check (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export print scale check (PDF) (export.scale_check)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export print scale check (PDF)` after typing it (export.scale_check)

![F-092](shots/90-sweep-commands-1366x768-92-finding-92.png)

### F-093 S3 Export bench packet (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export bench packet (PDF) (export.bench_packet)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export bench packet (PDF)` after typing it (export.bench_packet)

![F-093](shots/90-sweep-commands-1366x768-93-finding-93.png)

### F-094 S3 Export kitting list (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export kitting list (PDF) (export.kitting)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export kitting list (PDF)` after typing it (export.kitting)

![F-094](shots/90-sweep-commands-1366x768-94-finding-94.png)

### F-095 S3 Export safety function sheets (PDF) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export safety function sheets (PDF) (export.safety_sheets)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export safety function sheets (PDF)` after typing it (export.safety_sheets)

![F-095](shots/90-sweep-commands-1366x768-95-finding-95.png)

### F-096 S3 Export PDF of a variant is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PDF of a variant (export.variant_pdf)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PDF of a variant` after typing it (export.variant_pdf)

![F-096](shots/90-sweep-commands-1366x768-96-finding-96.png)

### F-097 S3 Export the spec sheet (.xlsx) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export the spec sheet (.xlsx) (export.spec)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export the spec sheet (.xlsx)` after typing it (export.spec)

![F-097](shots/90-sweep-commands-1366x768-97-finding-97.png)

### F-098 S3 Export for bulk edit (CSV files) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export for bulk edit (CSV files) (export.sheets_csv)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export for bulk edit (CSV files)` after typing it (export.sheets_csv)

![F-098](shots/90-sweep-commands-1366x768-98-finding-98.png)

### F-099 S3 Import I/O list (pages from a signal list) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Import I/O list (pages from a signal list) (plc.import_list)`

- Expected: typing the label lists the command
- Saw: no row starting with `Import I/O list (pages from a signal list)` after typing it (plc.import_list)

![F-099](shots/90-sweep-commands-1366x768-99-finding-99.png)

### F-100 S3 Import PLC tags is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Import PLC tags (plc.import_tags)`

- Expected: typing the label lists the command
- Saw: no row starting with `Import PLC tags` after typing it (plc.import_tags)

![F-100](shots/90-sweep-commands-1366x768-100-finding-100.png)

### F-101 S3 Export PLC I/O list (CSV) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PLC I/O list (CSV) (export.plc_csv)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PLC I/O list (CSV)` after typing it (export.plc_csv)

![F-101](shots/90-sweep-commands-1366x768-101-finding-101.png)

### F-102 S3 Export PLC tags (PLCopen XML) is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PLC tags (PLCopen XML) (export.plc_plcopen)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PLC tags (PLCopen XML)` after typing it (export.plc_plcopen)

![F-102](shots/90-sweep-commands-1366x768-102-finding-102.png)

### F-103 S3 Export PLC tags for TIA Portal is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PLC tags for TIA Portal (export.plc_tia)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PLC tags for TIA Portal` after typing it (export.plc_tia)

![F-103](shots/90-sweep-commands-1366x768-103-finding-103.png)

### F-104 S3 Export PLC tags for Studio 5000 is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PLC tags for Studio 5000 (export.plc_studio5000)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PLC tags for Studio 5000` after typing it (export.plc_studio5000)

![F-104](shots/90-sweep-commands-1366x768-104-finding-104.png)

### F-105 S3 Export PLC address plan is not found by its own name in the command field

Scenario `90-sweep-commands` at 1366x768. Kind: palette.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `sweep_commands`
4. `commands: Export PLC address plan (export.plc_address_plan)`

- Expected: typing the label lists the command
- Saw: no row starting with `Export PLC address plan` after typing it (export.plc_address_plan)

![F-105](shots/90-sweep-commands-1366x768-105-finding-105.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
