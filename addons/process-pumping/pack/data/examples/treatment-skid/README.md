# Water treatment with backwash, dosing and UV (example)

A 20 m3/h filter plant as the water treatment configurator draws it: raw water, backwash and rinse valves, a
5.5 kW backwash pump, two dosing pumps, a UV reactor and a laid-out cabinet. The sequence controller A1 waits
for the UV lamp, runs service, and on a high pressure drop over the filter (B2) settles, washes and rinses it.

Run it live: put the pump selectors on automatic, operate B1 (raw water pressure) and B4 (dosing tank filled),
turn on S90 and operate B3 when the lamp is ready. S92 starts a backwash by hand, S91 resets a fault. The
walk-through under `walkthroughs/` does the same. All sizes and ratings are planning values, not a verified
design; the UV dose is not calculated.
