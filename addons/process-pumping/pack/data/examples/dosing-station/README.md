# Dosing station with a contact tank, two pumps (example)

A dosing station for 40 m3/h of water as the dosing station configurator draws it: two dosing pumps on drives
that follow a flow meter, a solution tank in a bund, a contact tank of half an hour and an analyser behind it.
S90 says which pump leads; the other one takes over when its breaker trips.

Run it live: put the pump selectors S112 and S122 on automatic and open Simulate > Site > Dosing: contact
tank, or work the contacts by hand: B2 (tank not empty) and B1 (water flows) start the pump that leads, B3
(liquid in the bund) stops both. The walk-through under `walkthroughs/` does the same. All sizes and ratings
are planning values, not a verified design; which chemical and dose a water needs is not calculated.
