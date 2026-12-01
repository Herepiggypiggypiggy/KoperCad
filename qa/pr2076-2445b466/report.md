# PR 2076 evidence, source at git 2445b466344a80465e1f1e9da7c41f60c4bea9ce

Exact head 2445b466, 1366x768 and 1920x1080. check_layout in 2049/2049b before the edits, in 2050/2050b and at the end of 2051/2051b.

- 2049-device: 1 run(s): 1 passed, 0 failed
- 2049b-device: 1 run(s): 1 passed, 0 failed
- 2051-estimate: 1 run(s): 1 passed, 0 failed
- 2051b-estimate: 1 run(s): 1 passed, 0 failed
- 2050-heat: 1 run(s): 1 passed, 0 failed
- 2050b-heat: 1 run(s): 1 passed, 0 failed
- 16172: 1 run(s): 1 passed, 0 failed
- 16173: 1 run(s): 1 passed, 0 failed
- 1700-cabinet: 2 run(s): 2 passed, 0 failed
- 86-device: 1 run(s): 1 passed, 0 failed
- 2006a: 1 run(s): 1 passed, 0 failed
- 2006b: 1 run(s): 1 passed, 0 failed
- 41-3d: 6 run(s): 5 passed, 1 failed
- 44-3d: 1 run(s): 0 passed, 1 failed

## What the pictures show
- 2049/2049b: heat fields in Panel data; load factor 1.5 and Max ambient 99999 refused, messages read 'Load factor cannot be ...' and 'Max ambient cannot be ... use a temperature from -60 to 300 C' (the (x2) is the message repeat counter: the edit is sent on Enter and again when the field loses focus; not changed here).
- 2051/2051b: G1's estimated loss; after typing a new loss the 'Loss is an estimate' box is unticked.

## Regressions, baselined on clean main (f5d6be0) and on this head
Identical on both: 41-3d (1 of 6 fails, 'Space above' not on screen, plus one S4 in 1641), 44-3d ('Space above' not on screen, then click_text Rotate), 86-device (S4, 5 pairs), 2006a (S4, 1 pair). Pre-existing, none caused by this PR. All others pass with no findings.

2050/2050b are an extra pair for the ParaView message (export with no result says to simulate first; after a run it writes the file).
Pictures are small JPEGs (project mount refuses writes).
