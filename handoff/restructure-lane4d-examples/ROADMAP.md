# Lane 4D examples roadmap

Extra lane under Restructure lane 4D: cut the giant `draw` functions of the PLC and pump examples into page functions. Pure move, strings identical, no public changes. Lane 4D itself keeps the MCC example and the UI functions.

- [x] example_pump `draw` (this lane, PR from branch ws-4d-pump-example)
- [ ] example_plc `draw` (next PR, from main)

Gate for each: fmt, clippy -D warnings, project JSON hash identical before and after (G4), string literals identical, no `pub` line in the diff, novo-app tests green.
