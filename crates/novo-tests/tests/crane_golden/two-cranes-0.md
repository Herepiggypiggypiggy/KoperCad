# Crane

## Pages

- 00 Front matter
- 0 Table of contents
- 1 Incoming supply and main switch
- 2 Incoming supply and main switch
- 3 Control transformer and control distribution
- 4 Main contactor and feeders
- 5 E-stop chain, safety relay and main contactor
- 6 Control on: nothing moves until commanded again
- 7 Control transformer and control distribution
- 8 Main contactor and feeders
- 9 E-stop chain, safety relay and main contactor
- 10 Control on: nothing moves until commanded again
- 12 Pendant, two-step
- 11 Operator interface, crane side
- 14 Pendant, two-step
- 13 Operator interface, crane side
- 17 Crab travel, motor 1, brake and temperature
- 15 Crab travel, power, two speeds
- 16 Crab travel, power, two speeds: motion and trip contacts
- 18 Crab travel, temperature monitoring
- 19 Crab travel, temperature monitoring: motion and trip contacts
- 20 Crab travel, control, two speeds
- 21 Crab travel, limits per direction
- 24 Crab travel, motor 1, brake and temperature
- 22 Crab travel, power, two speeds
- 23 Crab travel, power, two speeds: motion and trip contacts
- 25 Crab travel, temperature monitoring
- 26 Crab travel, temperature monitoring: motion and trip contacts
- 27 Crab travel, control, two speeds
- 28 Crab travel, limits per direction
- 31 Hoist, motor 1, brake and temperature
- 29 Hoist, power, two speeds
- 30 Hoist, power, two speeds: motion and trip contacts
- 32 Hoist, temperature monitoring
- 33 Hoist, temperature monitoring: motion and trip contacts
- 34 Hoist, control, two speeds
- 35 Hoist, limits and overload
- 38 Hoist, motor 1, brake and temperature
- 36 Hoist, power, two speeds
- 37 Hoist, power, two speeds: motion and trip contacts
- 39 Hoist, temperature monitoring
- 40 Hoist, temperature monitoring: motion and trip contacts
- 41 Hoist, control, two speeds
- 42 Hoist, limits and overload
- 45 Bridge travel, motor 1, brake and temperature
- 46 Bridge travel, motor 2, brake and temperature
- 43 Bridge travel, power, two speeds
- 44 Bridge travel, power, two speeds: motion and trip contacts
- 47 Bridge travel, temperature monitoring
- 48 Bridge travel, temperature monitoring: motion and trip contacts
- 49 Bridge travel, control, two speeds
- 50 Bridge travel, limits per direction
- 53 Bridge travel, motor 1, brake and temperature
- 54 Bridge travel, motor 2, brake and temperature
- 51 Bridge travel, power, two speeds
- 52 Bridge travel, power, two speeds: motion and trip contacts
- 55 Bridge travel, temperature monitoring
- 56 Bridge travel, temperature monitoring: motion and trip contacts
- 57 Bridge travel, control, two speeds
- 58 Bridge travel, limits per direction
- 60 Parts list
- 70 Device list
- 80 Wire list
- 90 Terminal diagram
- 100 Cable overview
- 110 Plug overview
- 120 Design report
- 130 Commissioning checklist

## Design report

# Crane

96 pages, 208 terminals, 32 cables, 2 cranes.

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

### Crane 2, bridge

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 24.00 A | calculated | factor 1 x summed rated current 24.00 A |  |
| protection_type | In 25 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 63 A | derived | AC-3 >= 60.00 A (factor 2.5 x 2 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
| wire_mm2 | 4 mm2 | derived | our estimate: smallest section of the wire table for the 24.00 A protection setting; drop over the real cable length is not judged |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 2, crab

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 6.00 A | calculated | factor 1 x summed rated current 6.00 A |  |
| protection_type | In 6.3 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 16 A | derived | AC-3 >= 15.00 A (factor 2.5 x 1 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
| wire_mm2 | 1.5 mm2 | derived | our estimate: smallest section of the wire table for the 6.00 A protection setting; drop over the real cable length is not judged |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 2, hoist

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

### Crane 2, supply

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| supply_current_a | 50.00 A | calculated | sum of the protection settings of all motions, no diversity |  |
| wire_mm2 | 16 mm2 | derived | our estimate: smallest section of the wire table for the summed setting; drop over the real cable length is not judged |  |

## Open points

None.

