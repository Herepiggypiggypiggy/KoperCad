# PR 2079 evidence: crane model reading bar in the accent colour

Source at git ddf369f6875a938c07baaf9c755058570e776647. Follow-up to #2074 (reviewer nit: dark-brown fill hard to read). The accent now comes from the theme palette (the first version used a dark colour token and failed the theme role test).
Where: Simulate > Hoist in 3D, model row while a STEP file is read. Only the bar fill changed.
Scenarios 2074 and 2074b (1366x768, 1920x1080): 2 runs, 0 failed, 0 findings, check_layout clean. Pictures in shots/. Theme tests pass.
