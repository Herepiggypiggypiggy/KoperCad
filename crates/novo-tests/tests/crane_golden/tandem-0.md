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
- 7 Tandem feedback: crane OK and in tandem
- 8 Control transformer and control distribution
- 9 Main contactor and feeders
- 10 E-stop chain, safety relay and main contactor
- 11 Control on: nothing moves until commanded again
- 12 Tandem feedback: crane OK and in tandem
- 14 Tandem interface, crab cabinet
- 13 Tandem interface, crane cabinet
- 15 Tandem link between the two cranes
- 18 Tandem link between the two cranes
- 17 Tandem interface, crab cabinet
- 16 Tandem interface, crane cabinet
- 20 Pendant, two-step
- 19 Operator interface, crane side
- 22 Pendant, two-step
- 21 Operator interface, crane side
- 26 Crab travel, motor 1, brake and temperature
- 23 Signals from the tandem interface, crab travel and hoist
- 24 Crab travel, power, two speeds
- 25 Crab travel, power, two speeds: motion and trip contacts
- 27 Crab travel, temperature monitoring
- 28 Crab travel, temperature monitoring: motion and trip contacts
- 29 Crab travel, control, two speeds
- 30 Crab travel, limits per direction
- 34 Crab travel, motor 1, brake and temperature
- 31 Signals from the tandem interface, crab travel and hoist
- 32 Crab travel, power, two speeds
- 33 Crab travel, power, two speeds: motion and trip contacts
- 35 Crab travel, temperature monitoring
- 36 Crab travel, temperature monitoring: motion and trip contacts
- 37 Crab travel, control, two speeds
- 38 Crab travel, limits per direction
- 41 Hoist, motor 1, brake and temperature
- 39 Hoist, power, two speeds
- 40 Hoist, power, two speeds: motion and trip contacts
- 42 Hoist, temperature monitoring
- 43 Hoist, temperature monitoring: motion and trip contacts
- 44 Hoist, control, two speeds
- 45 Hoist, limits and overload
- 48 Hoist, motor 1, brake and temperature
- 46 Hoist, power, two speeds
- 47 Hoist, power, two speeds: motion and trip contacts
- 49 Hoist, temperature monitoring
- 50 Hoist, temperature monitoring: motion and trip contacts
- 51 Hoist, control, two speeds
- 52 Hoist, limits and overload
- 56 Bridge travel, motor 1, brake and temperature
- 57 Bridge travel, motor 2, brake and temperature
- 53 Signals from the tandem interface, bridge travel
- 54 Bridge travel, power, two speeds
- 55 Bridge travel, power, two speeds: motion and trip contacts
- 58 Bridge travel, temperature monitoring
- 59 Bridge travel, temperature monitoring: motion and trip contacts
- 60 Bridge travel, control, two speeds
- 61 Bridge travel, limits per direction
- 65 Bridge travel, motor 1, brake and temperature
- 66 Bridge travel, motor 2, brake and temperature
- 62 Signals from the tandem interface, bridge travel
- 63 Bridge travel, power, two speeds
- 64 Bridge travel, power, two speeds: motion and trip contacts
- 67 Bridge travel, temperature monitoring
- 68 Bridge travel, temperature monitoring: motion and trip contacts
- 69 Bridge travel, control, two speeds
- 70 Bridge travel, limits per direction
- 80 Parts list
- 90 Device list
- 100 Wire list
- 110 Terminal diagram
- 120 Cable overview
- 130 Plug overview
- 140 Design report
- 150 Commissioning checklist

## Design report

# Crane

110 pages, 238 terminals, 38 cables, 2 cranes.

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

