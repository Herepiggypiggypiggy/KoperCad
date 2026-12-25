# Booster set on drives, constant pressure (example)

The same set of three pumps as the booster example, now each on a frequency drive. A pressure transmitter
sends 4 to 20 mA through the analog input of every drive, and each drive turns its pump just fast enough to
hold the pressure. The pressure switches stay: they start the set, call the second pump and stop the set
when nobody uses water.

Run it live: turn the pump selectors to automatic and open Simulate > Site > Booster set. Compare the line of
the pressure, the starts in an hour and the kWh per m³ with the example without drives. The walk-through under
`walkthroughs/` works the switches. All sizes and ratings are planning values, and the pressure control
is a model of a common drive, not of one maker's.
