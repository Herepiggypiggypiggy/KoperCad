# Sewage lift, two submersible pumps with monitoring (example)

Two submersible pumps lift sewage out of a wet well, one on duty and one in standby. Float switches start
and stop them. Each pump has a thermostat in its winding, which stops it when it gets too hot, and a leak
sensor behind its shaft seal, which only lights a lamp: the pump may go on until its seal is replaced.

Run it live: turn both pump selectors to automatic and open Simulate > Site > Pump pit. The Faults fold
breaks a pump or lets a float hang, and "Break something for me" hides what is wrong. The walk-through
under `walkthroughs/` opens a leak sensor and a thermostat. All sizes and ratings are planning values.
