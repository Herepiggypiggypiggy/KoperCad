# Air handling unit with a water coil (example)

A 3000 m3/h air handling unit as the ventilation unit configurator draws it: supply and extract fan on
frequency drives, two dampers with end switches, a fire damper and frost thermostat that latch until the
reset, airflow proof, filter alarms and a water coil valve, with a laid-out cabinet.

Run it live: close the service switches S111 and S121, operate B1 (fire damper open) and B2 (no frost), turn
on S90 and press the reset S91. The fans start once B3 and B4 say the dampers are open. The walk-through
under `walkthroughs/` does the same. All sizes and ratings are planning values, not a verified design.

Or let the air do it: Simulate > Site > Air unit works the dampers' end switches, the airflow and filter
switches and the thermostats. S111, S121, S90 and the reset S91 stay yours.
