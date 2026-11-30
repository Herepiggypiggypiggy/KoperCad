# PR 2020 checks

Source at git 70524ef1f9 (HEAD.txt). Scenarios 9941 (macros, wire numbering, Size the enclosure, Enclosures list) and
9942 (EPLAN import, rails and ducts, 3D align strip, calculations), each at 1366x768 and 1920x1080: 4 runs, 0 failed.

check_layout: no clipped control. The only findings are S4 "controls may overlap" notes: hidden rows of scroll lists
(macro list) and docked stacks, checked in the pictures. Expectations that failed before the change and pass now:
Import... and Export pack... (macros), Renumber all and Digits (wire numbering), Enclosures..., Remove (list),
Spread down and Bottom (3D strip), Carries (rails).
