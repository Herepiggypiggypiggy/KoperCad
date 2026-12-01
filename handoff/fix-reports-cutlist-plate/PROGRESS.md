2026-11-30 17:40 UTC fixes written, tests, clippy and scenarios 154/155/71/1869/2101 pass; opening PR
2026-12-01 03:30 UTC #2046 merged; all follow-ups to #2022 merged; handoff updated
2026-12-01 04:45 UTC #2055 merged. PR B: Routes chips one per line, 1:1 template over 30 pages points to the plate drawing scale (preview and CLI), Edit undo names already named (#2033), regression test added; scenario 2172
- Reports J-L: print preview from a report ticks only its pages (REP-212), Export report (PDF) from the drawing opens Reports and asks (REP-213), whole page and wire numbers are numbers in Excel; scenarios 726, 9871, 19041a-c repaired (stale), 2231 and 2232 added.
- Reports M-P: Languages window has its "?" and fits at 1366x768, assembly build order runs cable cores with their cable (not cut), no doubled "Left out", commissioning/safety/standards exports on an empty project say "Nothing to report" (scenarios 2233, 2234).
- Reports Test B: empty report exports say nothing to write, a filter with no match says so and counts, copies/start limits are shown, the docked bench no longer pushes the report header under the list, CLI labels refuse a .xlsx/.pdf name (scenarios 2235-2237).
