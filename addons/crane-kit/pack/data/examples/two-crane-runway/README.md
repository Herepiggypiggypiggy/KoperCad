# Two cranes on one runway (anti-collision)

Two overhead cranes, `=CRN+CAB1` and `=CRN+CAB2`, run on the same 24 m runway and share its conductor rail (the potentials L1 L2 L3 PE). Each crane is the whole crane cabinet of the crane-cabinet example: two-speed hoist with spring brake, bridge and crab travel on frequency drives with screened motor cables, 48 V AC control from a 400 / 48 V transformer, a radio receiver (three output blocks) with a slow and a fast step per motion, a phase monitoring relay and a two-channel emergency stop on a safety relay (both run as Cogs). Nine pages per crane, its own laid-out enclosure (+CAB1, +CAB2), its own field devices (+FLD1, +FLD2) and its own interruption-point names (`C1.*`, `C2.*`), so the two control circuits never join by accident.

Page 7 (crane 1) and page 14 (crane 2) add the anti-collision. A distance unit `-B2` on the bridge end looks along the runway at the other crane and has three relay outputs that are **closed while the way is clear**: output 1 for the slow-down zone, outputs 2 and 3 for the stop zone (two outputs, two channels). They reach the cabinet through the strip `-X4` and the cable `=CRN-W130` (`W230`) and pull in the relays `-K91` (zone 1), `-K92` and `-K93` (zone 2, one per channel).

- Zone 1 (the other crane is near): `-K91` drops. The fast-step contact of the travel direction towards the other crane opens, so the crane slows to the slow step; lamp `-H3` lights. The slow step and the way back still work.
- Zone 2 (too near): `-K92` or `-K93` drops. Their contacts sit in series in both steps of that direction, so either channel alone stops the travel. The way back stays free.
- Crane 1 is cut **forward** (towards crane 2), crane 2 **backward** (towards crane 1). The cut is made in the 48 V paths between the receiver output block and the direction relays, through new interruption points `B.FW1.RX`, `B.FW2.RX` (crane 1) and `B.BK1.RX`, `B.BK2.RX` (crane 2).
- Fail-safe: a dead unit, a lost 48 V supply or a cut cable opens every output, which is the same as the other crane being in zone 2. The crane stops instead of driving on blind.

The function is also entered as the safety functions "Anti-collision" and "Anti-collision (2)" (Check > Safety functions), bound to the unit, the relays and the bridge drive, and compared with the crane kit's own set (Safety functions > From add-on set: set coverage). The example's values differ from the set on one point on purpose: the avoidance is P1 (the slow-down zone gives people time to step away), not P2, so the required level is PL d, which two channels of category 3 can reach. Change it if your risk assessment says otherwise.

Find it in the app under Start centre, the crane kit card "Two cranes on one runway (example)" (the crane kit add-on must be installed and on). The walk-through `walkthroughs/anti-collision.json` runs in Simulate: both cranes start, crane 1 drives forward and loses its fast step in zone 1 and its travel in zone 2 (each stop output alone is enough), drives backward freely, crane 2 does the same backward, a dead unit stops the crane, and the emergency stop of crane 1 leaves crane 2 running. The example gate checks it. The unit's outputs start open (a unit that is off reads as zone 2): operate the three outputs of `-B2` to say the way is clear.

Control on (pages 17 and 18, one per crane): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor of that crane stays out until its radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start a crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: as in the crane-cabinet example, the 48 V AC relays and contactors, the pole-changing hoist motor, the brake rectifier, the control transformer and the radio blocks are generic planning articles with a reason in `devices.toml`. The distance unit, the amber lamp and the 4x0.75 cable are generic as well.

Drive run (Simulate > Drive run): the four travel motors carry the drive properties and each crane has its own radio (Controller card, one per crane), so the bridge and crab of both cranes run on their drives from the drawn relays. Press the reset button of the crane (-S1 in the Live card) before the first command. Crane 1 backward runs at the slow step; the fast step is dropped by the end limit of the runway after about 2 m, because the crane stands near that end. Forward stays stopped until the anti-collision units are told the way is clear: their outputs start open on purpose (a unit that is off reads as zone 2). Operate the three outputs of `-B2` in the live view first, as the walk-through does.

Safe torque off and trips: each crane has two interface relays, `-K17` (safety relay contact 23/24) and `-K18` (contact 33/34), as the two
channels of its travel drives, and its phase fault lamp `-H1` is the external fault input of both of its travel motors. The emergency stop
`-S0` of a crane drops its own safety relay, so only that crane's drives report "Safe torque off" in the Drive run (and a lost mains
for a drive that was running); the other crane is not affected once its own safety relay has been reset. The discrepancy time is 0.5 s, estimated
(`trav_sto_discrepancy_s`). A behavioural model, no performance level or SIL is evaluated.

Limits: illustration only. Ratings, cable lengths, the 400 V / 10 kA supply and the reliability values of the unit (MTTFd 30 years) and the relays (B10d 1 000 000) are planning values, the heat figures are estimates, the stop distance and the zone distances belong to your crane's braking distance and are set on the unit (not in this model), and the protection settings are not a verified design. A model of the wiring, not a safety function, and not a certification of any lifting equipment. The enclosures are derived from the parts.

The spec is written by `addons/crane-kit/tools/gen_two_crane_runway.py` from the crane-cabinet folder (clone per crane plus the anti-collision page); edit the generated files by hand from here on or change the script and write them again.

Safe torque off wiring (pages 15 and 16): a contact of `-K17` feeds input STO_A and a contact of `-K18` feeds input
STO_B of the travel drives of each crane, from the drive 24 V. The inputs of several drives are looped through from one
contact per channel.
