# Site cabinet

The large example: a whole small site in one cabinet lineup. Seven sections, each its own enclosure:
`+CAB1` takes the incoming supply (250 A main switch, control breaker, 24 V supply) and `+CAB2` to
`+CAB7` are feeder sections with six direct-on-line motors each (raw water pumps, process pumps and
dosing, mixers and scrapers, conveyors, fans, utilities), 36 motors from 1.1 to 15 kW. Every motor has its
protection breaker, contactor, run selector and start button, and its own motor cable to the field.
The contactor holds itself in after the start button: after a breaker trip or a lost supply the motor
waits for a new start, even with its selector still on.
A start button that is kept pressed or has a stuck contact starts nothing: each feeder has a release relay
(K118 for feeder 18, and so on) that comes in only while its button is up. They are drawn on pages R2 to R7.

Each section is sized from its own parts by `novo_layout::fit`, placed by Place all, heat-checked on its
own and given its own named cable entries; every feeder section also has a 250 A busbar. The Cabinet
workspace opens one section at a time: pick the section in the cabinet switcher (or click a section in
the project tree).

Built from this spec folder (`kopercad-cli example build examples/site-plant --output out.kopercad`);
the folder is written by `tools/gen_site_example.py`, edit the script to change the plant. The app builds
the same spec from the copy embedded in the program. Find it in the app under File, Templates and
examples, "Site cabinet (example)".

Limits: illustration only. Sizes, ratings, cable lengths and the 400 V / 50 kA supply are planning values;
the parts are generic articles (no maker data). The sections are not wired to each other by cables: they
share the three phases, N, PE and 24 V by potential, as the busbars of a real lineup do. How to build an
example from a spec: `docs/examples/BUILDING.md`.
