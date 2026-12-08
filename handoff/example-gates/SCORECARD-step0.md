# Step 0 scorecard (measured 2026-12-08 on main 8b65980 plus the P2 gate runner; report mode)

Regenerate: `kopercad-cli example scorecard --repo . -o scorecard.md`. Goldens exist only for roller-door.

## Gates

| Example | build | checks | wiring | parts | cabinet | heat | sim | plc | golden | outputs | visual | docs | pass |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| motor-starter | done | partial | done | partial | partial | partial | partial | n/a | MISSING | partial | partial | partial | 3/12 |
| roller-door | done | done | MISSING | done | partial | partial | partial | n/a | done | done | partial | partial | 6/12 |
| pump-station | done | done | MISSING | done | partial | partial | partial | n/a | MISSING | partial | partial | partial | 4/12 |
| conveyor-line | done | done | done | done | partial | partial | partial | n/a | MISSING | partial | partial | partial | 5/12 |
| bottle-filling-line | done | done | MISSING | done | partial | partial | partial | done | MISSING | partial | partial | partial | 4/12 |
| plc-cabinet | done | done | done | done | partial | partial | partial | done | MISSING | partial | partial | partial | 5/12 |
| motor-control-centre | done | done | MISSING | done | partial | partial | partial | n/a | MISSING | partial | partial | partial | 4/12 |
| crane-cabinet | done | done | MISSING | done | partial | partial | partial | n/a | MISSING | partial | partial | partial | 4/12 |
| crane-simulation | done | done | MISSING | done | partial | partial | partial | n/a | MISSING | partial | partial | partial | 4/12 |
| emc | done | partial | MISSING | partial | partial | partial | partial | n/a | MISSING | partial | partial | partial | 2/12 |
| template-crane | done | partial | MISSING | MISSING | n/a | n/a | partial | n/a | MISSING | partial | partial | MISSING | 4/12 |
| template-pump-station | done | partial | MISSING | MISSING | n/a | n/a | partial | n/a | MISSING | partial | partial | MISSING | 4/12 |
| template-motor-control-centre | done | partial | MISSING | MISSING | n/a | n/a | partial | n/a | MISSING | partial | partial | MISSING | 4/12 |

## Components

| Example | 1 Structure | 2 Pages | 3 Symbols and devices | 4 Wiring | 5 Terminals and cables | 6 PLC and I/O | 7 Parts | 8 Cabinet | 9 Heat and airflow | 10 Simulation | 11 Norms and checks | 12 Outputs and teaching |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| motor-starter | done | partial | done | partial | partial | n/a | partial | partial | partial | partial | partial | partial |
| roller-door | done | partial | done | done | done | n/a | done | partial | partial | partial | done | partial |
| pump-station | done | partial | done | done | done | n/a | done | partial | partial | partial | done | partial |
| conveyor-line | done | partial | done | done | done | n/a | done | partial | partial | partial | done | partial |
| bottle-filling-line | done | partial | done | done | done | done | done | partial | partial | partial | done | partial |
| plc-cabinet | done | partial | done | done | done | done | done | partial | partial | partial | done | partial |
| motor-control-centre | done | partial | done | done | done | n/a | done | partial | partial | partial | done | partial |
| crane-cabinet | done | partial | done | done | done | n/a | done | partial | partial | partial | done | partial |
| crane-simulation | done | partial | done | done | done | n/a | done | partial | partial | partial | done | partial |
| emc | done | partial | done | partial | partial | n/a | partial | partial | partial | partial | partial | partial |
| template-crane | done | done | done | partial | n/a | n/a | MISSING | n/a | n/a | partial | partial | MISSING |
| template-pump-station | done | done | done | partial | n/a | n/a | MISSING | n/a | n/a | partial | partial | MISSING |
| template-motor-control-centre | done | done | done | partial | n/a | n/a | MISSING | n/a | n/a | partial | partial | MISSING |

## Details

### Motor starter (example) (motor-starter)

- G-build done: two builds identical (47449 bytes)
- G-checks partial: 0 errors, 1 warnings, 3 info
- G-wiring done: 33 wires, 0 overlaps, 0 open pins, 33 numbered, 0 clashing numbers
- G-parts partial: 7 of 7 devices have a part, 10 parts (0 without maker or order number), BOM gaps: 1
- G-cabinet partial: 8 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 7 % (target 35-60), 0 cable entries for 2 cables
- G-heat partial: tightest margin 19.7 K; 2 of 8 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/motor-starter/golden/
- G-outputs partial: drawing set exports (23 KB); no golden page count
- G-visual partial: 73 scenarios mention it, 53 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_starter)

- 1 Structure done: 2 structures, description yes
- 2 Pages partial: 2 drawn, 0 generated
- 3 Symbols and devices done: 9 devices (2 strips), 26 symbols, 0 duplicate tags
- 4 Wiring partial: 33 wires, 33 numbered, 0 sized, 6 potentials
- 5 Terminals and cables partial: 10 terminals, 2 cables (1 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts partial: 10 parts; 7 of 7 devices have a part, 10 parts (0 without maker or order number), BOM gaps: 1
- 8 Cabinet partial: 8 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 7 % (target 35-60), 0 cable entries for 2 cables
- 9 Heat and airflow partial: tightest margin 19.7 K; 2 of 8 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks partial: 0 errors, 1 warnings, 3 info
- 12 Outputs and teaching partial: drawing set exports (23 KB); no golden page count; README no, Start centre entry yes (file.example_starter)

### Roller door (example) (roller-door)

- G-build done: two builds identical (111465 bytes)
- G-checks done: 0 errors, 0 warnings, 0 info
- G-wiring MISSING: 85 wires, 3 overlaps, 0 open pins, 85 numbered, 0 clashing numbers
- G-parts done: 15 of 15 devices have a part, 16 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 14 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 14 % (target 35-60), 0 cable entries for 5 cables
- G-heat partial: tightest margin 15.3 K; 11 of 14 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden done: 4 golden files match
- G-outputs done: drawing set exports (56 KB)
- G-visual partial: 1 scenarios mention it, 1 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_door)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 4 drawn, 0 generated
- 3 Symbols and devices done: 18 devices (3 strips), 75 symbols, 0 duplicate tags
- 4 Wiring done: 85 wires, 85 numbered, 85 sized, 12 potentials
- 5 Terminals and cables done: 15 terminals, 5 cables (5 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts done: 16 parts; 15 of 15 devices have a part, 16 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 14 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 14 % (target 35-60), 0 cable entries for 5 cables
- 9 Heat and airflow partial: tightest margin 15.3 K; 11 of 14 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 0 info
- 12 Outputs and teaching partial: drawing set exports (56 KB); README no, Start centre entry yes (file.example_door)

### Pump station (example) (pump-station)

- G-build done: two builds identical (153091 bytes)
- G-checks done: 0 errors, 0 warnings, 0 info
- G-wiring MISSING: 104 wires, 2 overlaps, 0 open pins, 104 numbered, 0 clashing numbers
- G-parts done: 24 of 24 devices have a part, 19 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 23 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 15 % (target 35-60), 0 cable entries for 5 cables
- G-heat partial: tightest margin 3.3 K; 20 of 23 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/pump-station/golden/
- G-outputs partial: drawing set exports (75 KB); no golden page count
- G-visual partial: 4 scenarios mention it, 4 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_pump)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 5 drawn, 0 generated
- 3 Symbols and devices done: 27 devices (3 strips), 109 symbols, 0 duplicate tags
- 4 Wiring done: 104 wires, 104 numbered, 104 sized, 18 potentials
- 5 Terminals and cables done: 19 terminals, 5 cables (5 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts done: 19 parts; 24 of 24 devices have a part, 19 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 23 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 15 % (target 35-60), 0 cable entries for 5 cables
- 9 Heat and airflow partial: tightest margin 3.3 K; 20 of 23 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 0 info
- 12 Outputs and teaching partial: drawing set exports (75 KB); no golden page count; README no, Start centre entry yes (file.example_pump)

### Conveyor line (example) (conveyor-line)

- G-build done: two builds identical (188416 bytes)
- G-checks done: 0 errors, 0 warnings, 0 info
- G-wiring done: 132 wires, 0 overlaps, 0 open pins, 132 numbered, 0 clashing numbers
- G-parts done: 29 of 29 devices have a part, 22 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 27 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 15 % (target 35-60), 0 cable entries for 7 cables
- G-heat partial: tightest margin 14.9 K; 23 of 27 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/conveyor-line/golden/
- G-outputs partial: drawing set exports (92 KB); no golden page count
- G-visual partial: 2 scenarios mention it, 2 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_conveyor)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 5 drawn, 0 generated
- 3 Symbols and devices done: 33 devices (4 strips), 141 symbols, 0 duplicate tags
- 4 Wiring done: 132 wires, 132 numbered, 132 sized, 13 potentials
- 5 Terminals and cables done: 27 terminals, 7 cables (7 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts done: 22 parts; 29 of 29 devices have a part, 22 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 27 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 15 % (target 35-60), 0 cable entries for 7 cables
- 9 Heat and airflow partial: tightest margin 14.9 K; 23 of 27 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 0 info
- 12 Outputs and teaching partial: drawing set exports (92 KB); no golden page count; README no, Start centre entry yes (file.example_conveyor)

### Bottle filling line (example) (bottle-filling-line)

- G-build done: two builds identical (295490 bytes)
- G-checks done: 0 errors, 0 warnings, 7 info
- G-wiring MISSING: 206 wires, 1 overlaps, 0 open pins, 206 numbered, 0 clashing numbers
- G-parts done: 44 of 44 devices have a part, 37 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 30 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 13 % (target 35-60), 0 cable entries for 9 cables
- G-heat partial: tightest margin 8.0 K; 24 of 30 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc done: 4 cards, 44 channels (18 spare), 0 without address, 0 duplicate addresses
- G-golden MISSING: no examples/bottle-filling-line/golden/
- G-outputs partial: drawing set exports (158 KB); no golden page count
- G-visual partial: 1 scenarios mention it, 1 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_filling)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 10 drawn, 0 generated
- 3 Symbols and devices done: 50 devices (6 strips), 227 symbols, 0 duplicate tags
- 4 Wiring done: 206 wires, 206 numbered, 206 sized, 21 potentials
- 5 Terminals and cables done: 57 terminals, 9 cables (9 with a part)
- 6 PLC and I/O done: 4 cards, 44 channels (18 spare), 0 without address, 0 duplicate addresses
- 7 Parts done: 37 parts; 44 of 44 devices have a part, 37 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 30 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 13 % (target 35-60), 0 cable entries for 9 cables
- 9 Heat and airflow partial: tightest margin 8.0 K; 24 of 30 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 7 info
- 12 Outputs and teaching partial: drawing set exports (158 KB); no golden page count; README no, Start centre entry yes (file.example_filling)

### PLC cabinet (example) (plc-cabinet)

- G-build done: two builds identical (177375 bytes)
- G-checks done: 0 errors, 0 warnings, 7 info
- G-wiring done: 112 wires, 0 overlaps, 0 open pins, 112 numbered, 0 clashing numbers
- G-parts done: 29 of 29 devices have a part, 27 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 17 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 11 % (target 35-60), 0 cable entries for 4 cables
- G-heat partial: tightest margin 11.5 K; 12 of 17 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc done: 3 cards, 28 channels (8 spare), 0 without address, 0 duplicate addresses
- G-golden MISSING: no examples/plc-cabinet/golden/
- G-outputs partial: drawing set exports (89 KB); no golden page count
- G-visual partial: 1 scenarios mention it, 1 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_plc)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 6 drawn, 0 generated
- 3 Symbols and devices done: 34 devices (5 strips), 141 symbols, 0 duplicate tags
- 4 Wiring done: 112 wires, 112 numbered, 112 sized, 15 potentials
- 5 Terminals and cables done: 42 terminals, 4 cables (4 with a part)
- 6 PLC and I/O done: 3 cards, 28 channels (8 spare), 0 without address, 0 duplicate addresses
- 7 Parts done: 27 parts; 29 of 29 devices have a part, 27 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 17 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 11 % (target 35-60), 0 cable entries for 4 cables
- 9 Heat and airflow partial: tightest margin 11.5 K; 12 of 17 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 7 info
- 12 Outputs and teaching partial: drawing set exports (89 KB); no golden page count; README no, Start centre entry yes (file.example_plc)

### Motor control centre (example) (motor-control-centre)

- G-build done: two builds identical (202217 bytes)
- G-checks done: 0 errors, 0 warnings, 0 info
- G-wiring MISSING: 161 wires, 3 overlaps, 0 open pins, 161 numbered, 0 clashing numbers
- G-parts done: 31 of 31 devices have a part, 21 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 30 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 10 % (target 35-60), 0 cable entries for 5 cables
- G-heat partial: tightest margin 15.2 K; 18 of 30 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/motor-control-centre/golden/
- G-outputs partial: drawing set exports (102 KB); no golden page count
- G-visual partial: 6 scenarios mention it, 5 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_mcc)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 5 drawn, 0 generated
- 3 Symbols and devices done: 34 devices (3 strips), 136 symbols, 0 duplicate tags
- 4 Wiring done: 161 wires, 161 numbered, 161 sized, 9 potentials
- 5 Terminals and cables done: 24 terminals, 5 cables (5 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts done: 21 parts; 31 of 31 devices have a part, 21 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 30 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 10 % (target 35-60), 0 cable entries for 5 cables
- 9 Heat and airflow partial: tightest margin 15.2 K; 18 of 30 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 0 info
- 12 Outputs and teaching partial: drawing set exports (102 KB); no golden page count; README no, Start centre entry yes (file.example_mcc)

### Overhead crane cabinet (example) (crane-cabinet)

- G-build done: two builds identical (298874 bytes)
- G-checks done: 0 errors, 0 warnings, 1 info
- G-wiring MISSING: 248 wires, 5 overlaps, 0 open pins, 248 numbered, 0 clashing numbers
- G-parts done: 36 of 36 devices have a part, 25 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 36 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 14 % (target 35-60), 0 cable entries for 5 cables
- G-heat partial: tightest margin 2.2 K; 32 of 36 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/crane-cabinet/golden/
- G-outputs partial: drawing set exports (151 KB); no golden page count
- G-visual partial: 1 scenarios mention it, 1 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_crane)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 6 drawn, 0 generated
- 3 Symbols and devices done: 40 devices (4 strips), 212 symbols, 0 duplicate tags
- 4 Wiring done: 248 wires, 248 numbered, 248 sized, 31 potentials
- 5 Terminals and cables done: 29 terminals, 5 cables (5 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts done: 25 parts; 36 of 36 devices have a part, 25 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 36 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 14 % (target 35-60), 0 cable entries for 5 cables
- 9 Heat and airflow partial: tightest margin 2.2 K; 32 of 36 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 1 info
- 12 Outputs and teaching partial: drawing set exports (151 KB); no golden page count; README no, Start centre entry yes (file.example_crane)

### Overhead crane simulation (example) (crane-simulation)

- G-build done: two builds identical (301923 bytes)
- G-checks done: 0 errors, 0 warnings, 8 info
- G-wiring MISSING: 225 wires, 5 overlaps, 6 open pins, 225 numbered, 0 clashing numbers
- G-parts done: 40 of 40 devices have a part, 25 parts (0 without maker or order number), BOM gaps: 0
- G-cabinet partial: 36 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 14 % (target 35-60), 0 cable entries for 5 cables
- G-heat partial: tightest margin 2.2 K; 32 of 36 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/crane-simulation/golden/
- G-outputs partial: drawing set exports (151 KB); no golden page count
- G-visual partial: 4 scenarios mention it, 4 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_crane_sim)

- 1 Structure done: 1 structures, description yes
- 2 Pages partial: 6 drawn, 0 generated
- 3 Symbols and devices done: 44 devices (4 strips), 216 symbols, 0 duplicate tags
- 4 Wiring done: 225 wires, 225 numbered, 225 sized, 30 potentials
- 5 Terminals and cables done: 29 terminals, 5 cables (5 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts done: 25 parts; 40 of 40 devices have a part, 25 parts (0 without maker or order number), BOM gaps: 0
- 8 Cabinet partial: 36 placed, 0 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 14 % (target 35-60), 0 cable entries for 5 cables
- 9 Heat and airflow partial: tightest margin 2.2 K; 32 of 36 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks done: 0 errors, 0 warnings, 8 info
- 12 Outputs and teaching partial: drawing set exports (151 KB); no golden page count; README no, Start centre entry yes (file.example_crane_sim)

### Drive and signals (EMC example) (emc)

- G-build done: two builds identical (66585 bytes)
- G-checks partial: 0 errors, 4 warnings, 24 info
- G-wiring MISSING: 43 wires, 0 overlaps, 15 open pins, 33 numbered, 0 clashing numbers
- G-parts partial: 7 of 11 devices have a part, 10 parts (0 without maker or order number), BOM gaps: 8
- G-cabinet partial: 11 placed, 3 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 18 % (target 35-60), 0 cable entries for 3 cables
- G-heat partial: tightest margin 20.4 K; 1 of 11 devices have a limit
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/emc/golden/
- G-outputs partial: drawing set exports (31 KB); no golden page count
- G-visual partial: 15 scenarios mention it, 14 with check_layout; evidence not measured here
- G-docs partial: README no, Start centre entry yes (file.example_emc)

- 1 Structure done: 2 structures, description yes
- 2 Pages partial: 3 drawn, 0 generated
- 3 Symbols and devices done: 15 devices (4 strips), 38 symbols, 0 duplicate tags
- 4 Wiring partial: 43 wires, 33 numbered, 0 sized, 11 potentials
- 5 Terminals and cables partial: 15 terminals, 3 cables (1 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts partial: 10 parts; 7 of 11 devices have a part, 10 parts (0 without maker or order number), BOM gaps: 8
- 8 Cabinet partial: 11 placed, 3 unplaced, 0 collisions, 0 outside, 0 clearance, 0 duct overlaps, fill 18 % (target 35-60), 0 cable entries for 3 cables
- 9 Heat and airflow partial: tightest margin 20.4 K; 1 of 11 devices have a limit
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks partial: 0 errors, 4 warnings, 24 info
- 12 Outputs and teaching partial: drawing set exports (31 KB); no golden page count; README no, Start centre entry yes (file.example_emc)

### New crane project (template-crane)

- G-build done: two builds identical (386698 bytes)
- G-checks partial: 0 errors, 20 warnings, 82 info
- G-wiring MISSING: 165 wires, 0 overlaps, 39 open pins, 0 numbered, 0 clashing numbers
- G-parts MISSING: 0 of 57 devices have a part, 0 parts (0 without maker or order number), BOM gaps: 57
- G-cabinet n/a: no mounting plate in this example
- G-heat n/a: no panel in this example
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/template-crane/golden/
- G-outputs partial: drawing set exports (98 KB); no golden page count
- G-visual partial: 3 scenarios mention it, 3 with check_layout; evidence not measured here
- G-docs MISSING: README no, Start centre entry no

- 1 Structure done: 25 structures, description yes
- 2 Pages done: 5 drawn, 1 generated
- 3 Symbols and devices done: 57 devices (0 strips), 92 symbols, 0 duplicate tags
- 4 Wiring partial: 165 wires, 0 numbered, 0 sized, 11 potentials
- 5 Terminals and cables n/a: 0 terminals, 0 cables (0 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts MISSING: 0 parts; 0 of 57 devices have a part, 0 parts (0 without maker or order number), BOM gaps: 57
- 8 Cabinet n/a: no mounting plate in this example
- 9 Heat and airflow n/a: no panel in this example
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks partial: 0 errors, 20 warnings, 82 info
- 12 Outputs and teaching MISSING: drawing set exports (98 KB); no golden page count; README no, Start centre entry no

### New pump station project (template-pump-station)

- G-build done: two builds identical (107408 bytes)
- G-checks partial: 0 errors, 10 warnings, 21 info
- G-wiring MISSING: 40 wires, 0 overlaps, 20 open pins, 0 numbered, 0 clashing numbers
- G-parts MISSING: 0 of 18 devices have a part, 0 parts (0 without maker or order number), BOM gaps: 18
- G-cabinet n/a: no mounting plate in this example
- G-heat n/a: no panel in this example
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/template-pump-station/golden/
- G-outputs partial: drawing set exports (47 KB); no golden page count
- G-visual partial: 3 scenarios mention it, 3 with check_layout; evidence not measured here
- G-docs MISSING: README no, Start centre entry no

- 1 Structure done: 8 structures, description yes
- 2 Pages done: 4 drawn, 1 generated
- 3 Symbols and devices done: 18 devices (0 strips), 25 symbols, 0 duplicate tags
- 4 Wiring partial: 40 wires, 0 numbered, 0 sized, 4 potentials
- 5 Terminals and cables n/a: 0 terminals, 0 cables (0 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts MISSING: 0 parts; 0 of 18 devices have a part, 0 parts (0 without maker or order number), BOM gaps: 18
- 8 Cabinet n/a: no mounting plate in this example
- 9 Heat and airflow n/a: no panel in this example
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks partial: 0 errors, 10 warnings, 21 info
- 12 Outputs and teaching MISSING: drawing set exports (47 KB); no golden page count; README no, Start centre entry no

### New motor control centre project (template-motor-control-centre)

- G-build done: two builds identical (86775 bytes)
- G-checks partial: 0 errors, 11 warnings, 25 info
- G-wiring MISSING: 35 wires, 0 overlaps, 29 open pins, 0 numbered, 0 clashing numbers
- G-parts MISSING: 0 of 17 devices have a part, 0 parts (0 without maker or order number), BOM gaps: 17
- G-cabinet n/a: no mounting plate in this example
- G-heat n/a: no panel in this example
- G-sim partial: circuit solves; no scenario spec with end state and invariants
- G-plc n/a: no PLC cards
- G-golden MISSING: no examples/template-motor-control-centre/golden/
- G-outputs partial: drawing set exports (51 KB); no golden page count
- G-visual partial: 4 scenarios mention it, 4 with check_layout; evidence not measured here
- G-docs MISSING: README no, Start centre entry no

- 1 Structure done: 12 structures, description yes
- 2 Pages done: 5 drawn, 1 generated
- 3 Symbols and devices done: 17 devices (0 strips), 26 symbols, 0 duplicate tags
- 4 Wiring partial: 35 wires, 0 numbered, 0 sized, 4 potentials
- 5 Terminals and cables n/a: 0 terminals, 0 cables (0 with a part)
- 6 PLC and I/O n/a: no PLC cards
- 7 Parts MISSING: 0 parts; 0 of 17 devices have a part, 0 parts (0 without maker or order number), BOM gaps: 17
- 8 Cabinet n/a: no mounting plate in this example
- 9 Heat and airflow n/a: no panel in this example
- 10 Simulation partial: circuit solves; no scenario spec with end state and invariants
- 11 Norms and checks partial: 0 errors, 11 warnings, 25 info
- 12 Outputs and teaching MISSING: drawing set exports (51 KB); no golden page count; README no, Start centre entry no
