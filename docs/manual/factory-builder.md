# Factory builder: a whole site

Place machines on a floor plan, link them by power, control, network and product, and let KoperCAD read the plant back to you. Open it from **Simulate > Site > Factory builder**.

Every figure in the site report is a **planning value** made from the ratings in the machine descriptions. It is for comparing choices and finding gaps. It does not replace calculation, inspection or a safety validation.

## Build a site

- **Start from a template**: water treatment, food and drink, warehouse, woodworking, recycling and more. A template places the machines, areas, links and emergency stop.
- Or click a machine in the list at the left and click on the plan to place it. **Add area** makes a room.
- Link two machines by clicking a port on one and then a port on the other. Only ports of a matching kind connect.
- **Show on the plan** shows everything, or only power, control, network or process. Links that do not touch the selected machine are dimmed.
- **3D walk** looks at the site from above, lets you walk through it at eye height, or tours the machines.

## Wire the gaps

**Site report > Wire the gaps** lists what is still unconnected: a supply of the right voltage, a run command and a running signal on a PLC, the bus, and the emergency stop. Apply one line or all of them, then check them against your design.

## The site report

| Page | What it tells you |
| --- | --- |
| Load balance | Demand per board and feeder, and machines without a feeder |
| Cable schedule | Every cable with length, size or core count and voltage drop |
| Single line | A single-line diagram of the site, saved as SVG |
| Throughput | The bottleneck of each line and what a faster machine would give |
| Energy | kWh a day and a year, per machine and per product |
| Cost | A cost estimate with every price it used, which you can change |
| I/O list | Every PLC and remote channel with a proposed address |
| Bus layout | Stations, proposed IP addresses and cable lengths |
| Cause and effect | What each stop and interlock does to each machine, and the holes |
| Test sheets | A commissioning plan to tick off or print |
| What if | What stops when a machine or cable fails |
| Variants | Keep the figures, change the site, compare |

## Take it with you

Most pages save CSV. **Save site dossier** puts every report in one printable page. **Save layout drawing** writes the floor plan as DXF or SVG.
