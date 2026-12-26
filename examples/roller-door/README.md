# Roller door

Small example: a 0.75 kW door motor on a reversing starter with mutual interlock, top and bottom
position switches and a safety edge, A button kept pressed or stuck does not restart the door after the
stop button, a trip, the safety edge, a limit switch or a lost supply: release relays -K4 and -K5 come in
only while their button is up. 24 V DC control, a laid-out cabinet with heat, drilling and a
parts list over four pages.

Built from this spec folder (`kopercad-cli example build examples/roller-door out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Roller door (example)".

Limits: illustration only. Sizes and ratings are planning values; the parts are generic articles
(no maker data) and the safety edge is drawn, not assessed. The enclosure is derived from the parts.

Lesson: Learn, "Read a shipped example" (`assets/lessons/read-an-example`) opens this example. How to
build one from a spec: `docs/examples/BUILDING.md`.
