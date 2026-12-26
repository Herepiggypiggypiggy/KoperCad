# New motor control centre project (template)

A starting point for a motor control centre instead of a blank project: a structure tree (incoming section,
control section, one section per motor feeder), drawing pages filed under it with circuits from the standard
circuit library (`docs/CIRCUIT-LIBRARY.md`), and the cover pages as one generated "Front matter" page. The New
project window picks the number of feeders (1 to 8) and whether the feeders reverse (contactor pair).

Find it in the app: Start centre, "Templates and examples", "Motor control centre" (command `file.new_mcc`).

Built by `novo_examples::gallery::template::plants`; the scorecard builds it with four feeders and a fixed issue
date. It is a template, not a finished design: ratings are left for the project, so devices carry no catalogue
parts until Assign parts proposes them. The mains supply, the 24 V control supply and the connections between
the circuits are drawn, so a new project runs in the live view as it is; wire numbers are given when the numbering
scheme is chosen. The scorecard keeps the parts gates below "done" on purpose. The finished example with real parts is "Motor control centre (example)".

One limit of the generated feeders: a trip or a lost supply drops the contactor and a new start is needed, but
there is no start release relay, so a start button kept pressed or with a stuck contact starts its motor again
once the breaker or the supply is back.
