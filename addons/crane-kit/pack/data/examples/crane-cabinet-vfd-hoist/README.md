# Overhead crane with drive hoist

The crane cabinet with a frequency drive on the hoist too: hoist, bridge and crab travel each run on a
drive with a screened motor cable. The hoist drive (`-U11`, 5.5 kW) sits behind a motor protection
breaker and a line contactor, its spring brake (`-Y11`) hangs on a rectifier and a brake
contactor (`-K16`) that the drive's brake relay output (a contact of `-U11` on page 4) feeds. A 48 V AC control circuit from a 400 / 48 V
transformer and a radio receiver (three blocks) give a slow and a fast step per motion: up (`-K11`),
down (`-K12`) and fast (`-K14`) are relays whose contacts close the drive inputs on page 6, next to
the travel commands. The emergency-stop chain and the main key of the radio sit in the main contactor
rung, so a dropped chain drops every motion. End limits stop the fast step only. Eight pages (the last is control on): supply,
hoist drive and brake, travel drives, hoist relays and brake, travel relays, drive commands.

Differences from the pole-changing "Overhead crane cabinet (example)": no direction and speed
contactors on the hoist power circuit, no star-point contactor, a 4G2.5 screened motor cable (`-W11`)
and a drive with its own speed ramps, so the hoist can creep and run fast without switching motor
windings.

Two devices run Cogs (Simulate > Cogs): the phase monitoring relay `-B1` and the safety relay `-K1`
behind the two-channel emergency stop `-S0` (monitored reset with `-S1`), as in the crane cabinet. A
simulation aid, not a safety function. The hoist motor `-M11` carries the Drive hoist properties
(2000 kg hook load, generic 5.5 kW values) and the devices the drive reads, so Simulate > Drive run
starts the hoist from the drawing: the radio's up relay closes the drive input, the drive ramps, its
brake relay output closes and the brake contactor releases the brake. The walk-through
`walkthroughs/radio-drive.json` checks the relays, the brake contactor (with the drive relay output
closed by hand) and the command reaching the hoist drive input; the speed is the Drive run's job. A model
with generic values, not a measurement.

Safe torque off: two interface relays, `-K17` (safety relay contact 23/24) and `-K18` (contact 33/34), stand
for the two channels of the hoist drive. Energised means torque allowed. When the emergency stop drops
the safety relay, both open: the Drive run shows "Safe torque off", the drive makes no torque at once
and the brake closes at once, so the load is only held by the brake (the hook travel until it stops is
listed). The same press also drops the main contactor, so the run lists the lost mains as well. After the reset the drive runs again only on a new run command. When the two
channels disagree for longer than the discrepancy time, torque stays off until both have been low and
then high again. The discrepancy time is 0.5 s, estimated: it is a property of the motor (`dh_sto_discrepancy_s`)
and no norm value. The phase fault lamp `-H1` is wired as the external fault input of the drive
(`dh_ext_fault`): a lit lamp (lost phase) trips a stopped drive with an external fault, latched until the
reset input; a running drive trips on the lost mains first.
A behavioural model, no performance level or SIL is evaluated.

Built from this spec folder (`kopercad-cli example build addons/crane-kit/pack/data/examples/crane-cabinet-vfd-hoist out.kopercad`).
Find it in the app under Start centre, "Overhead crane with drive hoist (example)", once the
Crane kit add-on is installed.

Control on (page 8): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor stays out until the radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start the crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: the 48 V AC relays, the hoist drive and motor, the brake rectifier, the control transformer,
the radio blocks and the limit switches are generic planning articles with a reason in `devices.toml`;
the starter catalogue has no maker data for them yet.

Limits: illustration only. Ratings, cable lengths and the 400 V / 10 kA supply are planning values,
the heat figures are estimates and the protection settings are not a verified design. A model of the
wiring, not a safety function. The enclosure is derived from the parts.

Safe torque off wiring (page 7): a contact of `-K17` feeds input STO_A and a contact of `-K18` feeds input
STO_B of the hoist drive, from the drive 24 V. The inputs of several drives are looped through from one
contact per channel.
