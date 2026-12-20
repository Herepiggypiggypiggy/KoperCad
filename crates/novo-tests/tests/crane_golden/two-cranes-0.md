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
- 20 Title page
- 21 Contents
- 22 Structure overview
- 23 Revision control
- 24 Project data
- 25 Terminal list
- 26 Cable list
- 27 Parts list
- 28 Order list
- 29 Rails and interruption points
- 30 Plug pin overview
- 31 Check results
- 32 Design report
- 33 Open points
- 37 Cable gland table
- 38 Commissioning checklist
- 15 Cabinet layout
- 16 Mounting plate
- 36 Installation overview
- 34 Cabinet layout
- 35 Mounting plate
- 40 Pendant, two-step
- 39 Operator interface, crane side
- 42 Pendant, two-step
- 41 Operator interface, crane side
- 44 Crab travel, motor 1, brake and temperature
- 43 Crab travel, power, two speeds
- 45 Crab travel, temperature monitoring
- 46 Crab travel, control, two speeds
- 47 Crab travel, limits per direction
- 49 Crab travel, motor 1, brake and temperature
- 48 Crab travel, power, two speeds
- 50 Crab travel, temperature monitoring
- 51 Crab travel, control, two speeds
- 52 Crab travel, limits per direction
- 54 Hoist, motor 1, brake and temperature
- 53 Hoist, power, two speeds
- 55 Hoist, temperature monitoring
- 56 Hoist, control, two speeds
- 57 Hoist, limits and overload
- 59 Hoist, motor 1, brake and temperature
- 58 Hoist, power, two speeds
- 60 Hoist, temperature monitoring
- 61 Hoist, control, two speeds
- 62 Hoist, limits and overload
- 63 Control transformer and control distribution
- 64 Main contactor and feeders
- 65 E-stop chain, safety relay and main contactor
- 66 Control transformer and control distribution
- 67 Main contactor and feeders
- 68 E-stop chain, safety relay and main contactor
- 69 Incoming supply and main switch
- 70 Incoming supply and main switch
- 72 Bridge travel, motor 1, brake and temperature
- 73 Bridge travel, motor 2, brake and temperature
- 71 Bridge travel, power, two speeds
- 74 Bridge travel, temperature monitoring
- 75 Bridge travel, control, two speeds
- 76 Bridge travel, limits per direction
- 78 Bridge travel, motor 1, brake and temperature
- 79 Bridge travel, motor 2, brake and temperature
- 77 Bridge travel, power, two speeds
- 80 Bridge travel, temperature monitoring
- 81 Bridge travel, control, two speeds
- 82 Bridge travel, limits per direction
- 90 Parts list
- 100 Device list
- 110 Wire list
- 120 Terminal diagram
- 130 Cable overview
- 140 Plug overview

## Design report

# Crane

82 pages, 196 terminals, 32 cables, 2 cranes.

## Design values

### Crane 1, bridge

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 24.00 A | calculated | factor 1 x summed rated current 24.00 A |  |
| protection_type | In 25 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 63 A | derived | AC-3 >= 60.00 A (factor 2.5 x 2 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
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
| protection_setting_a | 20.00 A | calculated | factor 1 x summed rated current 20.00 A |  |
| protection_type | In 25 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 32 A | derived | AC-3 >= 30.00 A (factor 1.5 x 1 x fast current, floor 12 A) |  |
| contactor_small | 12 A | derived | AC-3 >= 12.00 A (count x slow current, floor 12 A) |  |
| contactor_set | 1 small (slow winding) + 3 large contactors | derived | by drive kind and winding layout |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 2, bridge

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 24.00 A | calculated | factor 1 x summed rated current 24.00 A |  |
| protection_type | In 25 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 63 A | derived | AC-3 >= 60.00 A (factor 2.5 x 2 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

### Crane 2, crab

| Item | Value | Basis | Reason | Table row |
| --- | --- | --- | --- | --- |
| protection_setting_a | 6.00 A | calculated | factor 1 x summed rated current 6.00 A |  |
| protection_type | In 6.3 A | derived | smallest breaker (of the preferred frame) whose range contains the setting |  |
| contactor | 16 A | derived | AC-3 >= 15.00 A (factor 2.5 x 1 x fast current, floor 12 A) |  |
| contactor_set | direction pair + slow and fast contactors, no star-point contactor | derived | by drive kind and winding layout |  |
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
| brake_module | none | derived | conical rotor: brake released by the motor field |  |
| temperature_monitoring | one PTC relay with phase monitoring, PTCs of all motors in series | derived | one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present |  |

## Open points

None.

