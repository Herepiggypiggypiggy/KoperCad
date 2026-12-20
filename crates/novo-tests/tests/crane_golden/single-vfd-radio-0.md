# Crane

## Pages

- 0 Table of contents
- OP Open points
- 1 Title page
- 2 Contents
- 3 Structure overview
- 4 Revision control
- 5 Project data
- 6 Terminal list
- 7 Cable list
- 8 Parts list
- 9 Order list
- 10 Rails and interruption points
- 11 Plug pin overview
- 12 Check results
- 13 Design report
- 14 Open points
- 17 Installation overview
- 18 Cable gland table
- 19 Commissioning checklist
- 15 Cabinet layout
- 16 Mounting plate
- 20 Radio receiver, supply and stop relays
- 21 Radio receiver, outputs to the crane
- 22 Radio receiver, crane side
- 23 Fast-step release relays
- 24 Fast-step release relays
- 25 Fast-step release relays
- 27 Crab travel, motor 1, brake and temperature
- 26 Crab travel, power, two speeds
- 28 Crab travel, temperature monitoring
- 29 Crab travel, control, two speeds
- 30 Crab travel, limits per direction
- 31 Hoist, motor 1, brake and temperature
- 32 Hoist, temperature monitoring
- 33 Hoist, limits and overload
- 34 Hoist, frequency drive, power
- 35 Hoist, frequency drive, control
- 36 Control transformer and control distribution
- 37 Main contactor and feeders
- 38 E-stop chain, safety relay and main contactor
- 39 Incoming supply and main switch
- 41 Bridge travel, motor 1, brake and temperature
- 42 Bridge travel, motor 2, brake and temperature
- 40 Bridge travel, frequency drive, power
- 43 Bridge travel, temperature monitoring
- 44 Bridge travel, frequency drive, control
- 45 Bridge travel, limits per direction
- 50 Parts list
- 60 Device list
- 70 Wire list
- 80 Terminal diagram
- 90 Cable overview
- 100 Plug overview

## Design report

# Crane

45 pages, 91 terminals, 16 cables, 1 cranes.

## Design values

### Crane 1, bridge

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| drive | choose outside the table | to check | no drive with output >= 48.00 A, also not when split |  |
| brake_module | brake contactor | derived | drive-fed: brake fed separately, switched by the drive's brake relay output |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 1, crab

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 6.00 A | calculated | factor 1 x summed rated current 6.00 A |  |
| protection_type | In 6.3 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 16 A | derived | AC-3 >= 15.00 A (factor 2.5 x 1 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 1, hoist

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| drive | choose outside the table | to check | no drive with output >= 40.00 A, also not when split |  |
| brake_module | brake contactor | derived | drive-fed: brake fed separately, switched by the drive's brake relay output |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

## Open points

- crane 1 bridge: drive to check (no drive with output >= 48.00 A, also not when split)
- crane 1 hoist: drive to check (no drive with output >= 40.00 A, also not when split)

