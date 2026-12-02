2026-11-30 17:40 UTC fixes written, tests, clippy and scenarios 154/155/71/1869/2101 pass; opening PR
2026-12-01 03:30 UTC #2046 merged; all follow-ups to #2022 merged; handoff updated
2026-12-01 04:45 UTC #2055 merged. PR B: Routes chips one per line, 1:1 template over 30 pages points to the plate drawing scale (preview and CLI), Edit undo names already named (#2033), regression test added; scenario 2172
- Reports J-L: print preview from a report ticks only its pages (REP-212), Export report (PDF) from the drawing opens Reports and asks (REP-213), whole page and wire numbers are numbers in Excel; scenarios 726, 9871, 19041a-c repaired (stale), 2231 and 2232 added.
- Reports M-P: Languages window has its "?" and fits at 1366x768, assembly build order runs cable cores with their cable (not cut), no doubled "Left out", commissioning/safety/standards exports on an empty project say "Nothing to report" (scenarios 2233, 2234).
- Reports Test B: empty report exports say nothing to write, a filter with no match says so and counts, copies/start limits are shown, the docked bench no longer pushes the report header under the list, CLI labels refuse a .xlsx/.pdf name (scenarios 2235-2237).
2026-12-02 03:30 UTC Mixed-script PDF lines: a line is split into runs by face (Inter, then the font pack fonts), drawn on one baseline; single-face lines byte-identical; troubleshooting wording for -Pack All fixed
2026-12-02 04:30 UTC #2170 merged. PR: right-to-left lines in a left-anchored label sit against the right edge of the text box; combining marks (Hebrew points, Arabic vowel signs) stay after their letter when a run is reversed and are centred over it (moves out and back in a TJ array); width unchanged
2026-12-02 11:00 UTC Second pass: CLI template page cap (#2182), sheet import checks (#2184), CLI machine variant (#2185), Enter in I/O import review in Reports workspace
2026-12-02 12:00 UTC Second pass: narrow-page table headers set on two lines or smaller, not cut (WIR B25)
- #2190: heading on narrow pages now wraps/shrinks too; evidence qa/pr2190-cab91049
2026-12-02 11:30 UTC Second pass: PDF contents page rows link to their pages (PageLayout.rows)
2026-12-02 10:20 UTC Second pass: CLI export template refuses above MAX_TEMPLATE_PAGES (300), shared with the app (REP-264)
- Test-only PR: the unedited-export fixture loop also reads qa/fixtures/*.kopercad
- Test-only PR: CLI wire cut, labels and PDF follow the chosen machine (lead follow-up to #2185)
- Test-only PR: Ctrl+Z/Ctrl+S wait behind the I/O import review (same as every dialog) and work after Esc
- Test-only PR: the fixture round-trip test names every skipped fixture and fails on an unlisted one
