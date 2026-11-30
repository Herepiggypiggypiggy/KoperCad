# Field devices and Place all overflow

Source: qa-weird reports (field sensors, generators and batteries landed on the plate).

Already on main: `novo-layout::site` (plate, door, field), the Mounted row in the Cabinet inspector, Place all for every panel, plate enlarging.

Added here:
- `site_of` reads the drawn symbol: everything under `sensors/`, batteries and generators are in the field (`SiteSource::Symbol`). A stated `mounting_site = plate` on the device wins. Power supplies stay in the cabinet.
- The device list gets a "Mounted" column when any device is on the door or in the field (nl: Gemonteerd).
- The FieldDeviceInCabinet check says when the symbol is the reason.
- Place all (all panels): when even the biggest plate (2.5 m a side) is full, the rest moves to the next cabinet (+CAB gives +CAB2, up to 20 more). Moved devices take the new location in their tag. The new cabinet gets the same plate size and no enclosure, which the banner says.

Where to find it: Cabinet, Place all; Reports, Device list; Cabinet inspector, Mounted.
Not done: heat and sizing already skip field devices via `belonging`; a per-page location default is not built.
