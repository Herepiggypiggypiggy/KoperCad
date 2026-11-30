# Plant data and voltage drop: roadmap

Scope: the plant a project is drawn for (several voltage networks, frequency, earthing, hazardous zone, IP class), a stated distance per device, and the voltage drop and sizing results that follow. Source: qa-weird reports 03, 10, 13, 18.

## Done (first PR)
- `novo-checks::plant`: networks (`plant.networks`), earthing, zone, IP class, device `network`, `distance_m`, `zone`, `ip_required`; checks as `ProblemKind::PlantData`; `remote_runs` table.
- Voltage drop reads the wire's own voltage, else its device's network; length falls back to the device distance; current falls back to a remote device's `flc_a`.
- Cut list: `stated distance` length basis (not an estimate). Cable proposals: a device with a distance is remote.
- Autopilot: a wire of a declared DC network with no current is unresolved, not the smallest size.
- UI: Check > Electrical inputs > Plant; Inspector > Calculation inputs rows Full-load current, Power, Distance, Network.

## Next
- Check > Calculations lists motor feeders and the VFD feeder (fish farm finding 2) and shows the remote-run drop there.
- Part chooser filters and ranks by network voltage/phases/frequency (ship PSU picker).
- Autopilot sizes a heater from `power_w` and the network voltage.
- Per-network short-circuit data (3.3 kV primary, 1 kV drive side); Ik fields still assume one LV supply.
- Ambient from plant into cable rating, DC cable ladder (battery systems 4 to 50 mm2), red/black polarity rule.
- Place network and zone as a symbol/page property so a page can say which network it is on.
