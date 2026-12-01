2026-12-01 05:50 UTC thread started; checked CAB findings against main; PR A (rail marks, tag rows, tight-rail note) written with tests; CLI dxf patch saved for PR B
2026-12-01 06:25 UTC PR #2067 (rail marks) opened, head ce6a8d96; evidence committed in qa/pr2067-ce6a8d96
2026-12-01 07:00 UTC #2067 merged; branch restarted from main; PR B (CLI export plate .dxf, pdf-only for drill-plan and template) applied
2026-12-01 08:30 UTC #2073 export file rule (replace own, keep changed) head bd9e56e6
2026-12-01 09:10 UTC #2073 extra evidence (2161, 46, 21 pass; 47 red on clean main 039e75d9 too) in qa/pr2073-4a1aa386
2026-12-01 09:45 UTC #2077 duct marks head 9c1d621b; next: scenario 47 (Issue revision focus)

- 2026-12-01: #2083 merged (Issue revision focus, scenario 47 + guard 2190). CLI `export dxf` / `export plate` keep a DXF another CAD program saved (next free `<stem> (n).dxf`, note on stdout); own PR.
- 2026-12-01: #2088 merged. All CLI file exports go through one `write_output` helper: our PDF/DXF replaced with a note, foreign PDF/DXF kept as "(n)", markerless formats (CSV, Excel, PLC) replaced with "note: replaced". Own PR (INS J-L finding).
