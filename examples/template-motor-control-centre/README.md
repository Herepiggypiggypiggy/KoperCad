# New motor control centre project (template)

A starting point for a motor control centre instead of a blank project: a structure tree (incoming section,
control section, one section per motor feeder), drawing pages filed under it with circuits from the standard
circuit library (`docs/CIRCUIT-LIBRARY.md`), and the cover pages as one generated "Front matter" page. The New
project window picks the number of feeders (1 to 8) and whether the feeders reverse (contactor pair).

Find it in the app: Start centre, "Templates and examples", "Motor control centre" (command `file.new_mcc`).

Built by `novo_examples::gallery::template::plants`; the scorecard builds it with four feeders and a fixed issue
date. It is a template, not a finished design: ratings are left for the project, so devices carry no catalogue
parts until Assign parts proposes them, the circuits' supply points stay open for the person to connect, and
wire numbers are given when the numbering scheme is chosen. The scorecard keeps the parts and wiring gates
below "done" on purpose. The finished example with real parts is "Motor control centre (example)".
