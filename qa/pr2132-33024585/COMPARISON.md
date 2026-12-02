# PR 2132: branch vs clean main, wiring and starter-example sweep

Sweep: 115 scenarios (every scenario with wire, wiring, potential, junction, route or autowire in its name, outside the cabinet ones, plus every Schematic scenario that opens the starter example), 173 runs at 1366x768 and 1920x1080 each side, 570 pictures compared pixel by pixel.

Main: clean main 7353823, no changes. Branch: code 3302458566 less the later scene-dump `editor_notice` field (the sweep binary is cda6296, which differs from the head only by that dump-only field and scenarios 20186/20187).

Pass/fail: identical on both sides. The same 11 runs fail on both (1584, 1855-1920, 192, 59, 736b-1920, 790b-1920, 9820: all fail on main too, not touched here). Differences:
- 20184 and 20185 (the new branch-dot scenarios) fail on main and pass on the branch: the guard.
- 260-3d-empty-wire-heat-and-emc-hint at 1920x1080 failed on main in this run (a `Quick` button not enabled yet, a timing flake) and passed on the branch; it passed on main at 1366x768 and does not draw wires.

Pictures: 418 of 570 are pixel-identical. The other 152 differ only in:
- the status bar's file path or message text (temp folder names carry the process id): the largest group, e.g. 1611, 196, 2111, 47, 52, 9450, 9451;
- timing: animated feed ring brightness (121, 733), hover tips (1603-04, 20160, 20161, 190), the live heat field values (32-wire-runs-panel, a running simulation), live-current animation (338/339: a 2 px line);
- the learn lesson panels (210, 212, 731, 733): boxes a few tens of pixels wide that move with the lesson's timing, no drawing;
- the two new scenarios' own finding pictures.
The pictures that could have shown a drawing change (121, 1850, 24, 32, 338, 339, 61, 1603) were rerun on both binaries: only the pulsing feed ring (121), a hover tip (1603) and heat values (32) still differ; the others came out identical. No wire, junction or potential drawing differs: 0 unexplained differences.

Where a branch dot would show, the starter example (motor starter) has no wires that share a stretch, so none of the 173 pictures changes: the dot only appears for wires that leave one pin together and part at a corner (the new fixture qa/fixtures/branch-dots.novo).
