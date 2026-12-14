# Motor starter, live demo

A clean one-sheet motor starter made for the live view, for clips and for screenshots. A 0.75 kW motor
runs on a direct-on-line starter: motor protection breaker `-Q1`, contactor `-K1`, a four-core motor
cable `-W1` from the terminal strip `-X1`, start `-S1` and stop `-S0` buttons with the contactor's own
holding contact, and a run lamp `-H1`. The power circuit is on the left, the control circuit in the
middle and the lamp on the right.

Press Start in the live view and the contactor holds itself in; press Stop or trip the breaker and it
drops out.

The drawing uses right-angle wires only on a 4 mm grid, keeps the feeds well inside the border and the
title block, and leaves clear room around the contactor's contact image.

Built from this spec folder (`kopercad-cli example build examples/motor-starter-live out.kopercad`); the
app builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Motor starter, live demo (example)", or in the command search as "Open example: demo
starter". The walk-through `walkthroughs/start-hold-stop.json` is checked by the example gate.

The teaching motor starter ("Motor starter (example)") is a different example and keeps its deliberate
flaws for the lessons and the design-review course.

Limits: illustration only. Ratings are planning values, the parts are generic articles except the
contactor and push buttons, and nothing here is a verified design.
