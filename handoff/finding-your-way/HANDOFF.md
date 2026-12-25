# Finding your way: handoff (2026-12-25 06:50Z)

Night order: features for finding your way in the program, stacked pull requests. Branches are
`claude/project-thread-cdd4fv-<suffix>`. Each stack merges bottom up; each PR's base is the one below it,
the lowest targets main. The two stacks are independent of each other.

## Stack A: touch and pen (merge order)

| Order | PR | Branch suffix | State | Head | Title |
| --- | --- | --- | --- | --- | --- |
| 1 | 3601 | touch1 | merged | fa3c1570 | Touch: long press on the drawing opens the context menu |
| 2 | 3614 | touch2 | open, draft | 0b4ea71d | Touch: two fingers pan and pinch the drawing and the 3D view |
| 3 | 3649 | touch3 | open, draft | 1a6caa67 | Touch: a second finger cancels what the first had begun |
| 4 | 3669 | touch4 | open, draft | f730d6fd | Touch: finger-sized hit targets at Touch density |
| 5 | 3739 | touch5 | open, draft | 5ba6710d | View > Touch layout: one setting for touch-sized rows and large buttons |
| 6 | 3748 | touch6 | open, draft | 12066b74 | Touch layout: a bar for undo, cancel, finish, rotate and delete |
| 7 | 3760 | touch7 | open, draft | 135147e9 | Touch: one finger turns the 3D view |
| 8 | 3775 | touch8 | open, draft | 9deb7c61 | Touch layout: bigger check boxes, scroll bars, window edges and dividers |
| 9 | 3786 | touch9 | open, draft | c4fbe3ff | Touch: two fingers pan and pinch the factory builder plan |
| 10 | 3796 | touch10 | open, draft | a704c2de | Touch bar: Fit, and on the cabinet plate and 3D view |
| 11 | 3807 | touch11 | open, draft | 50e3e276 | Touch bar: Select more, to pick several things without Shift |
| 12 | 3823 | touch12 | open, draft | 6ef1b47b | Touch: a finger tap on the drawing does something (fix) |
| 13 | 3876 | touch13 | open, draft | bb6557c9 | Touch: a manual page and a first-touch pointer to Touch layout |
| 14 | 3879 | touch14 | open, draft | 40b22332 | Touch layout: problem triangles can be tapped |
| 15 | 3895 | touch15 | open, draft | d5ae9097 | Touch: drag and drop by finger lands (fix) |
| 16 | 3902 | touch16 | open, draft | 99bc0d2f | Touch: a tap on the place wheel chooses (fix) |

Tested: full `cargo test -p novo-app --lib` passed on touch16 before main was merged into the stack; after that
merge only clippy and a filtered run (456 passed) on the top. Intermediate merged heads were not each tested.
Nothing has been tried on touch hardware. No palm rejection or pen pressure (winit does not tell pen from finger).
3823 (a finger tap does nothing without it) matters most.

## Stack B: tooltips, readability, speed (merge order)

| Order | PR | Branch suffix | State | Head | Title |
| --- | --- | --- | --- | --- | --- |
| 1 | 3639 | view1 | merged | aa636790 | Kit: rich tooltip with keycap and drawn picture |
| 2 | 3642 | view2 | open, draft | 5b345179 | Tool rail tooltips: live key and drawn pictures |
| 3 | 3687 | view3 | open, draft | 4472a1de | Ctrl+K: high contrast and interface size commands |
| 4 | 3693 | view4 | open, draft | ebfa8e0e | Slow-frame log with a budget per view |
| 5 | 3700 | view5 | open, draft | 6aa03a71 | Headless frame budget test per view |
| 6 | 3713 | view6 | open, draft | 1566f9bf | Preferences: smallest text on the drawing |
| 7 | 3719 | view7 | open, draft | daed9566 | Top bar tooltips: rich form, keys from the keymap |
| 8 | 3725 | view8 | open, draft | 3d9b959c | Ctrl+K: theme, reduce motion and control density |
| 9 | 3735 | view9 | open, draft | c86a498e | Preferences: light animation for slow computers |
| 10 | 3753 | view10 | open, draft | 026fb205 | Show frame time on screen |
| 11 | 3761 | view11 | open, draft | 3177e1a9 | Tooltips open for keyboard focus |
| 12 | 3770 | view12 | open, draft | 64925566 | Preferences: how quickly tooltips open |
| 13 | 3778 | view13 | open, draft | 09e7fcb6 | Slow-frame log: project size |
| 14 | 3793 | view14 | open, draft | 039bd924 | Ctrl+K: step the smallest text on the drawing |
| 15 | 3798 | view15 | open, draft | ffcde31c | Interface size 90 percent |
| 16 | 3811 | view16 | open, draft | 9a11bbdc | Tooltip pictures: wire shapes and auto-connect |
| 17 | 3814 | view17 | open, draft | beaf0a4b | Slow computer: suggest lighter drawing once |
| 18 | 3821 | view18 | open, draft | a8457e96 | Tooltip pictures: cabinet and 3D tools |
| 19 | 3829 | view19 | open, draft | 8ba40a74 | Tooltips: no typed keys on Turn and Back |
| 20 | 3835 | view20 | open, draft | f4d8013d | Reports: faster frames on large projects |
| 21 | 3851 | view21 | open, draft | d423e6d9 | Terminals drawer: no more multi-second frames on large projects |
| 22 | 3861 | view22 | open, draft | 7159eec8 | Cables drawer: cache the cable list per revision |
| 23 | 3880 | view23 | open, draft | 869f92be | Flags: count and filter without sorting every flag each frame |
| 24 | 3887 | view24 | open, draft | baf7eba8 | Plate menu: keys come from the keymap |
| 25 | 3896 | view25 | open, draft | fe08500c | Problems list: step keys come from the keymap |
| 26 | 3913 | view26 | open, draft | 77200593 | Hints that name a key read it from the keymap |
| 27 | 3915 | view27 | open, draft | 7c3379e3 | Guard: idle views do not keep redrawing |
| 28 | 3925 | view28 | open, draft | cadacc3e | Tooltips: pictures for six more rail tools |
| 29 | 3948 | view29 | open, draft | d0190cfc | Terminal proposals: rank pages once |
| 30 | 4033 | view30 | open, draft | 1686e512 | Drawer tabs: tooltip with the tab's key |

Tested: filtered tests per PR; then a full novo-app lib run on view30 found two failures (lesson registry,
panel lint), both fixed and re-run with the crates touched. Intermediate heads not each rebuilt. No QA
screenshots or scenarios for any PR. view10 adds the frame time readout to the panel lint allow list; a reviewer
should confirm that. Timings quoted in the PRs are from unoptimised builds.

## Traps

- Worktrees sharing one CARGO_TARGET_DIR gave stale build results. Use one target per worktree when disk allows.
- A new command needs the lesson registry and the novo-workflow command snapshot updated.
- Filtered test runs missed those; run the whole lib tests before asking for review.
