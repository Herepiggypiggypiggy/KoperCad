# Air handling unit with a two-stage electric heater (example)

A 3000 m3/h air handling unit as the ventilation unit configurator draws it, with direct-on-line fans and an
electric heater in two stages. Each stage has its own contactor and thermostat (B9, B10), the overheat limiter
B8 cuts both, and the fans run on for two minutes after the unit is switched off.

Run it live as the walk-through under `walkthroughs/` does: service switches S111 and S121, B1, B2, S90, then
the reset S91 and the damper switches B3 and B4. B5 proves the airflow. All sizes and ratings are planning
values, not a verified design.

Or let the air do it: Simulate > Site > Air unit works the dampers' end switches, the airflow and filter
switches and the thermostats. S111, S121, S90 and the reset S91 stay yours.
