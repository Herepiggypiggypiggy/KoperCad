# Held and unblocked lessons (standards rule, the owner 2026-12-15)

Rule (13:51 and 13:52Z): norm content only from a norm we hold and have read; never guessed or taken from other sources.
Read 2026-12-15 from the company norms folder: IEC 60204-1:2018 cl. 7.5, 9 (summary `handoff/norms/iec-60204-1-2018-control-circuits.md`),
IEC 60204-32:2008 cl. 9, 14.6, 14.7 (`handoff/norms/iec-60204-32-2008-hoist-control.md`). Also held and not yet read for this lane: EN 15011:2020,
ISO 13849-1/-2, ISO 13850 (own summary exists), IEC 61310.

## Written (batch 1, TIN-216 Control circuit craft)
| Lesson | Norm basis |
| --- | --- |
| ctl-stop-wins | 60204-1 9.2.3.3, 9.2.3.4, 7.5 |
| ctl-reversing-interlock | 60204-1 9.3.4, 60204-32 9.3.4 |
| ctl-end-limit | 60204-32 9.3.2, 9.2.5.1 |
| ctl-brake-follows-drive | 60204-32 14.7, 9.2.5.3, 9.3.4 |

## Still held (no norm we hold covers it, or a build lane is missing)
| Lesson | Waits on |
| --- | --- |
| ctl-sequencing (start order, proving feedback) | norm text on sequences is thin (60204-1 9.2.3.2 only says interlocks give the right sequence); needs an example with sequenced starts and a decision from the owner |
| ctl-io-list (spares, PNP/NPN, naming) | IEC 81346, IEC 61131-2: not in the norms folder |
| ctl-24v-budget | IEC 61131-2 not held; vendor notes are not allowed; build lanes B1-B3 |
| ctl-analog-loop, ctl-ground-loop | NAMUR NE43 not held; build lanes B1-B3 |
| ctl-fieldbus-plan, ctl-io-link, ctl-remote-io | IEC 61158/61784, IEC 62439-2, EN 50174-2, IEC 61131-9 not held; build lanes B1-B3 |
| mirror contacts / forced-guided feedback lesson | IEC 60947-4-1 and 60947-5-1 not held (60204-1 only names them) |
| ctl-crane-capstone (KOP-403) | needs EN 15011 and 60204-32 read in full, ISO 13849-1/-2 for the safety part; lanes A5-A10 |
| shield and segregation | ALU-311, owned by the Aluminium EMC thread |
