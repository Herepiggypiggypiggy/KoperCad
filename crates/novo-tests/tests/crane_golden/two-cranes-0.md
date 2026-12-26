# Crane

## Pages

- 00 Front matter
- 0 Table of contents
- 1 Incoming supply and main switch
- 2 Incoming supply and main switch
- 3 Control transformer and control distribution
- 4 Main contactor and feeders
- 5 E-stop chain, safety relay and main contactor
- 6 Control transformer and control distribution
- 7 Main contactor and feeders
- 8 E-stop chain, safety relay and main contactor
- 10 Pendant, two-step
- 9 Operator interface, crane side
- 12 Pendant, two-step
- 11 Operator interface, crane side
- 14 Crab travel, motor 1, brake and temperature
- 13 Crab travel, power, two speeds
- 15 Crab travel, temperature monitoring
- 16 Crab travel, control, two speeds
- 17 Crab travel, limits per direction
- 19 Crab travel, motor 1, brake and temperature
- 18 Crab travel, power, two speeds
- 20 Crab travel, temperature monitoring
- 21 Crab travel, control, two speeds
- 22 Crab travel, limits per direction
- 24 Hoist, motor 1, brake and temperature
- 23 Hoist, power, two speeds
- 25 Hoist, temperature monitoring
- 26 Hoist, control, two speeds
- 27 Hoist, limits and overload
- 29 Hoist, motor 1, brake and temperature
- 28 Hoist, power, two speeds
- 30 Hoist, temperature monitoring
- 31 Hoist, control, two speeds
- 32 Hoist, limits and overload
- 34 Bridge travel, motor 1, brake and temperature
- 35 Bridge travel, motor 2, brake and temperature
- 33 Bridge travel, power, two speeds
- 36 Bridge travel, temperature monitoring
- 37 Bridge travel, control, two speeds
- 38 Bridge travel, limits per direction
- 40 Bridge travel, motor 1, brake and temperature
- 41 Bridge travel, motor 2, brake and temperature
- 39 Bridge travel, power, two speeds
- 42 Bridge travel, temperature monitoring
- 43 Bridge travel, control, two speeds
- 44 Bridge travel, limits per direction
- 50 Parts list
- 60 Device list
- 70 Wire list
- 80 Terminal diagram
- 90 Cable overview
- 100 Plug overview
- 110 Design report
- 120 Commissioning checklist

## Design report

# Crane

82 pages, 208 terminals, 32 cables, 2 cranes.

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

