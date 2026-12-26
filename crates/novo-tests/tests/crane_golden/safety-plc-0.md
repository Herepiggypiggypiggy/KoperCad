# Crane

## Pages

- 00 Front matter
- 0 Table of contents
- 1 Incoming supply and main switch
- 2 Control transformer and control distribution
- 3 Main contactor and feeders
- 4 E-stop chain, safety relay and main contactor
- 5 Control on: nothing moves until commanded again
- 6 Status contacts for the radio receiver or the safety PLC
- 7 Safety PLC supply and monitored control feed
- 8 Safety outputs: E-stop feed, safe torque off, hoist stop relay pairs
- 10 Pendant, two-step
- 9 Operator interface, crane side
- 13 Crab travel, motor 1, brake and temperature
- 11 Crab travel, power, two speeds
- 12 Crab travel, power, two speeds: motion and trip contacts
- 14 Crab travel, temperature monitoring
- 15 Crab travel, temperature monitoring: motion and trip contacts
- 16 Crab travel, control, two speeds
- 17 Crab travel, limits per direction
- 20 Hoist, motor 1, brake and temperature
- 18 Hoist, power, two speeds
- 19 Hoist, power, two speeds: motion and trip contacts
- 21 Hoist, temperature monitoring
- 22 Hoist, temperature monitoring: motion and trip contacts
- 23 Hoist, control, two speeds
- 24 Hoist, limits and overload
- 25 Safety inputs
- 26 Feedback of safety contactors and overload trips
- 29 Bridge travel, motor 1, brake and temperature
- 30 Bridge travel, motor 2, brake and temperature
- 27 Bridge travel, power, two speeds
- 28 Bridge travel, power, two speeds: motion and trip contacts
- 31 Bridge travel, temperature monitoring
- 32 Bridge travel, temperature monitoring: motion and trip contacts
- 33 Bridge travel, control, two speeds
- 34 Bridge travel, limits per direction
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

54 pages, 109 terminals, 16 cables, 1 cranes.

## Design values

### Crane 1, bridge

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 24.00 A | calculated | factor 1 x summed rated current 24.00 A |  |
| protection_type | In 25 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 63 A | derived | AC-3 >= 60.00 A (factor 2.5 x 2 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
| wire_mm2 | 4 mm2 | derived | our estimate: smallest section of the wire table for the 24.00 A protection setting; drop over the real cable length is not judged |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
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
| protection_setting_a | 20.00 A | calculated | factor 1 x summed rated current 20.00 A |  |
| protection_type | In 25 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 32 A | derived | AC-3 >= 30.00 A (factor 1.5 x 1 x fast current, floor 12 A) |  |
| contactor_small | 12 A | derived | AC-3 >= 12.00 A (count x slow current, floor 12 A) |  |
| contactor_set | 1 small (slow winding) + 3 large contactors | derived | by drive kind and winding layout |  |
| wire_mm2 | 4 mm2 | derived | our estimate: smallest section of the wire table for the 20.00 A protection setting; drop over the real cable length is not judged |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 1, supply

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| supply_current_a | 50.00 A | calculated | sum of the protection settings of all motions, no diversity |  |
| wire_mm2 | 16 mm2 | derived | our estimate: smallest section of the wire table for the summed setting; drop over the real cable length is not judged |  |

## Open points

None.

