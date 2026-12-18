# ALU-314 Cost-smart design: what exists, what is missing

Written 2026-12-15 for the Aluminium lead and the cost lane thread. The three lessons in `assets/lessons/alu-314-*`
(status `early`) teach only what the program does today and say what is missing inside the lesson text. Every
GAP below is also a comment at the top of the lesson file that needs it.

## What the program has today (checked in the app and in the code)

| Fact | Where | Used by |
| --- | --- | --- |
| The bill of materials has Qty, maker, order number, type, description, Length (m), Used by; no price column | Reports > Bill of materials (`report.bom`) | alu-314-buying-list |
| The cut list counts wires per size and metres | Reports > Cut list (`report.cutlist`) | alu-314-buying-list |
| Plate needed = device area with gaps, divided by (1 - duct share) and (1 - free space); the enclosure list holds name, outside size, plate, margin, material, wall, IP; no price | Cabinet > Size enclosure (`cabinet.size-enclosure`), `novo_layout::sizing::recommend` | alu-314-plate-and-enclosure |
| The starter catalogue has no prices (Parts > Quality, chip Price counts every part); prices come only with a supplier import or a table import with a price column, as list prices with a date | Parts window (`parts.browser`), `novo_parts::quality_report`, `parts/table.rs` | alu-314-one-part-per-job |
| Duplicate candidates with reason "Same type number, different order numbers" (variants may share a type number on purpose) | Parts > Duplicates, `novo_parts::duplicate_groups` | alu-314-one-part-per-job |

## Missing for the cost lane (each blocks a lesson step that is written as a plan in this list, not in the lesson)

| # | Missing | Blocks | Owner |
| --- | --- | --- | --- |
| C1 | A price on project parts and a price column in the bill of materials (quantity times list price, total, rows with no price flagged) | buying list: step after "cables" that opens the priced BOM; the "no-price" step then changes from "missing" to "read the total" | cost lane |
| C2 | Cable cost: price per metre times the cut list length, per cross-section | buying list: a step that ranks cable rows by cost | cost lane |
| C3 | Enclosure price on the enclosure list, and sizing that ranks the enclosures that fit by price (and by heat) | plate and enclosure: replaces the "no price" sentence in step 7; add a step "cheapest that still cools" | cost lane + sizing |
| C4 | Standardisation view: for a duplicate group, the price and the usage count per article, and a "replace with this one" action on the devices | one part per job: sort a group by price, merge, watch the BOM quantity grow | cost lane + parts |
| C5 | A cost estimate window (parts, cables, enclosure, labour hours) with an honest "estimate" label and the list of rows it could not price | the planned lesson 4 "Read the estimate" | cost lane |
| C6 | Engineering hours saved by variants: needs an example with project options (no shipped example has options; `@example:<id>` lesson bases other than roller-door and the add-on examples are not opened by the Learn window yet) | planned lesson 5 "Variants save engineering hours" | examples + learn |
| C7 | Copper size trade-off: the Calculations Circuits tab needs rated current and length typed on each circuit before it names the smallest passing cross-section; the shipped examples leave these empty. Quote no ampacity numbers until the licensed IEC 60364-5-52 tables are loaded | planned lesson "Copper: right-sized, not oversized" | examples + norms |
| A1 | Anchors for the Cabinet Size inputs (Free space, Ducts, Ambient max, Inside max), the Enclosures button, and the Parts window tabs (Parts, Quality, Duplicates, Review) and the Price chip, so a step can tick on them and "Do it for me" can run them | the "try it" step in plate and enclosure; the quality and duplicates steps in one part per job (now reading steps) | app |
| A2 | The Parts window at 1920x1080 opens over the docked Learn card (the card starts near x=1600, the dialog ends at x=1748): the card's Next button is hidden, so lesson 3 cannot be finished at 1920 without dragging the window | one part per job (walk 31442 at 1920 fails at step 4) | app (dialog bounds vs the docked card) |
| L1 | Lesson base `@example:<id>` for any spec example: `learn/mod.rs` opens only roller-door and add-on examples, so lessons on the pump station or the motor control centre fail to start ("no shipped example"); the replay test does not catch it | any lesson on a bigger base | learn |

## Lessons planned for when the lane lands (not written, listed so nobody writes them twice)

4. Read the estimate (C5): what is priced, what is flagged, what the number is not.
5. Variants save engineering hours (C6): one project, two machines, the BOM differences.
6. Copper: right-sized, not oversized (C7, with licensed tables): smallest passing section vs cable cost vs voltage drop.
7. Capstone for the cost lane: take a flawed, expensive design and cut cost without losing a check (needs the defect-project grader, `docs/learning/CURRICULUM.md` KOP-401, and C1 to C5).
