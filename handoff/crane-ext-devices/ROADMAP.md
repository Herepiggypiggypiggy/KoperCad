# Crane external devices (lane L3b of the crane configurator port)

Scope: external devices of the crane generator, every option the original configurator offers, designed for KoperCAD.
Plan: /mnt/project-files/handoff/crane-configurator-port/PLAN.md (item B7, lane L3b). Plan and generator owner: crane pages thread.

Done (branch claude/project-thread-3co1ua, see HANDOFF.md):
- One page set per device, filed under the device's own hoist unit and panel (before, the module drew one device only).
- Rows per crane (`crane`), `count` repeats a row, at most four per crane, `auto` residual-current settled.
- Sizing reaches the pages and the design report (breaker, wire, 32 A cabinet step, transformer, grab contactor).
- New kinds: fixed 400 V connection, 400 V grab reel with selector switch.
- Problems listed, never silent: unit the crane lacks, devices beyond four, current above the socket, 230 V without RCD.
- Gate: 25 combinations of kind, feed, unit, panel and crane count, no open device pin and no overlap.

Next (not done):
- Mirrored arrangement of crane 2 (reel side) and a unit "both" shortcut, if the owner wants them.
- Reel length input (`reel_length_m` stays "to confirm").
- Terminal far-side pins and the overlaps on the rest of the crane are the page-quality lane's, not counted here.
- The kit's module sets are copies of the generator templates: the same edit belongs in the template source.
