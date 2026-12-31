# Crane

## Pages

- 00 Front matter
- 0 Table of contents
- 1 Incoming supply and main switch
- 2 Control transformer and control distribution
- 3 Main contactor and feeders
- 4 E-stop chain, safety relay and main contactor
- 5 Control on: nothing moves until commanded again
- OP Open points
- 6 Radio receiver, supply and stop relays
- 7 Radio receiver, outputs to the crane
- 8 Radio receiver, crane side
- 9 Fast-step release relays
- 10 Fast-step release relays
- 11 Fast-step release relays
- 14 Crab travel, motor 1, brake and temperature
- 12 Crab travel, power, two speeds
- 13 Crab travel, power, two speeds: motion and trip contacts
- 15 Crab travel, temperature monitoring
- 16 Crab travel, temperature monitoring: motion and trip contacts
- 17 Crab travel, control, two speeds
- 18 Crab travel, limits per direction
- 19 Hoist, motor 1, brake and temperature
- 20 Hoist, temperature monitoring
- 21 Hoist, temperature monitoring: motion and trip contacts
- 22 Hoist, limits and overload
- 23 Hoist, frequency drive, power
- 24 Hoist, frequency drive, power: motion and trip contacts
- 25 Hoist, frequency drive, control
- 26 Hoist, frequency drive, control: motion and trip contacts
- 29 Bridge travel, motor 1, brake and temperature
- 30 Bridge travel, motor 2, brake and temperature
- 27 Bridge travel, frequency drive, power
- 28 Bridge travel, frequency drive, power: motion and trip contacts
- 31 Bridge travel, temperature monitoring
- 32 Bridge travel, temperature monitoring: motion and trip contacts
- 33 Bridge travel, frequency drive, control
- 34 Bridge travel, frequency drive, control: motion and trip contacts
- 35 Bridge travel, limits per direction
- 40 Parts list
- 50 Device list
- 60 Wire list
- 70 Terminal diagram
- 80 Cable overview
- 90 Plug overview
- 100 Design report
- 110 Commissioning checklist

## Design report

# Crane

54 pages, 97 terminals, 16 cables, 1 cranes.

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
| wire_mm2 | 1.5 mm2 | derived | our estimate: smallest section of the wire table for the 6.00 A protection setting; drop over the real cable length is not judged |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 1, hoist

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| drive | choose outside the table | to check | no drive with output >= 40.00 A, also not when split |  |
| brake_module | brake contactor | derived | drive-fed: brake fed separately, switched by the drive's brake relay output |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 1, supply

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| supply_current_a | 6.00 A | calculated | sum of the protection settings of all motions, no diversity |  |
| wire_mm2 | 1.5 mm2 | derived | our estimate: smallest section of the wire table for the summed setting; drop over the real cable length is not judged |  |

## Open points

- crane 1 bridge: drive to check (no drive with output >= 48.00 A, also not when split)
- crane 1 hoist: drive to check (no drive with output >= 40.00 A, also not when split)

