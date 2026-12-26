# Signal recorder: PR stack and remaining list (night run 2026-12-24)

Stack, in merge order (bottom first):

1. PR 3598: Measure view, delays. MERGED.
2. PR 3611, `claude/project-thread-wkaezk-rec-2-triggers` (base main): pulse, combination, current, Nth occurrence; stop or mark. In review.

Scenarios 21137 to 21141 pass at both sizes.

Remaining, in order (each one PR, stacked on the one before):

3. Cursors: value of every row at A and B, snap to the nearest change, drag, step to next or previous change.
4. Calculated channels: AND, OR, NOT, XOR of rows; motor current above a threshold.
5. Zoom and an overview strip for long recordings.
6. Saved channel sets (per user, by tag name).
7. Compare two recordings: save one to a file, load it as a faint reference, list the differences.
8. Export the chart as a picture (PNG) and as a PDF page. CSV, SVG and VCD export already exist.
9. Own ideas: event log view (time, signal, change), operation counts over a session, record PLC inputs and outputs.

Code: engine `crates/novo-sim/src/recorder*.rs`, window `crates/novo-app/src/app/recorder/`.
