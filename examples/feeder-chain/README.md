# Feeder chain

Three breakers in series ahead of a motor starter, on one sheet, made for the protection lessons. A
63 A main breaker `-Q10` feeds a 25 A distribution breaker `-Q11`, which feeds the motor protection
breaker `-Q1`, the contactor `-K1`, the motor terminal strip `-X1` and a 0.75 kW motor `-M1`. Start `-S1`
and stop `-S0` buttons with the contactor's own holding contact and a run lamp `-H1` make it a working
starter. The power circuit is on the left, the control circuit in the middle and the lamp on the right.

Why it exists: none of the other examples has two protective devices in series, so the Protection
window's Selectivity tab and Map show nothing on them. Here the Protection window has three devices in a
row, a 25 kA main breaker and a 10 kA distribution breaker on a 10 kA supply (raise the supply fault current and back-up protection comes into question) and a starter
whose coordination type is not stated by any maker.

Built from this spec folder (`kopercad-cli example build examples/feeder-chain out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Feeder chain (example)", or in the command search as "Open example: feeder chain". The
walk-through `walkthroughs/start-hold-stop.json` is checked by the example gate.

Limits: illustration only. The ratings are generic planning articles with no maker data, the selectivity
the Protection window reports rests on generic trip bands (marked as estimates), and nothing here is a
verified design.
