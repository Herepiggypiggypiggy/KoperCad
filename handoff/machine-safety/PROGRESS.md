2026-12-07 14:00 UTC thread started from norms audit lane D.
2026-12-07 15:00 UTC novo-safety SIL route and stop categories with tests; safety functions use them (commit 1).
2026-12-07 15:30 UTC rules estop-reset and coil-return, Safety window fields (commit 2); handoff written.
2026-12-07 16:00 UTC coordinator gaps closed except a published worked example (hosts blocked); clippy clean.
2026-12-07 16:20 UTC published Siemens case moved to backlog by the owner; workspace tests running.
2026-12-07 19:30 UTC follow-up PR: SIL route banner, 'no SIL claimed' wording, coil-return rewritten to test the direct reference (a contact in the return leg now fails) with the protective-device exception; scenario 62062. Still not modelled: 13850 4.1.1 priority, 4.4.4 device fault.
2026-12-07 22:10 UTC rules iec60204.estop-station (4.4.2: every station with operating devices has an e-stop; device property station, project machine.estop_stations_exempt) and estop-label (4.4.6: label_symbol contains 5638); scenario 62064. Data is free-form device properties like latching.
2026-12-07 21:20 UTC ISO 13850 priority rule iec60204.estop-priority (4.1.1 of the 2006 edition: nothing across the e-stop contact), tests, scenario 62063. Device fault (4.4.4, 4.5.2) is covered by the existing break-contact rule; start-command-while-stopped and software logic are not judged.
2026-12-07 23:30 UTC Inspector Operator section (Station for operating devices, Label symbol for e-stops) and property sheet rows via novo_parts::operator_roles; scenario 62065.
