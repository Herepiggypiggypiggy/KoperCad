# Crane

## Pages

- 0 Table of contents
- OP Open points
- 2 Tandem interface, crab cabinet
- 1 Tandem interface, crane cabinet
- 3 Tandem link between the two cranes
- 6 Tandem link between the two cranes
- 5 Tandem interface, crab cabinet
- 4 Tandem interface, crane cabinet
- 7 Title page
- 8 Contents
- 9 Structure overview
- 10 Revision control
- 11 Project data
- 12 Terminal list
- 13 Cable list
- 14 Parts list
- 15 Order list
- 16 Rails and interruption points
- 17 Plug pin overview
- 18 Check results
- 19 Design report
- 20 Open points
- 23 Installation overview
- 24 Cable gland table
- 25 Commissioning checklist
- 26 Tandem installation overview
- 27 Title page
- 28 Contents
- 29 Structure overview
- 30 Revision control
- 31 Project data
- 32 Terminal list
- 33 Cable list
- 34 Parts list
- 35 Order list
- 36 Rails and interruption points
- 37 Plug pin overview
- 38 Check results
- 39 Design report
- 40 Open points
- 44 Cable gland table
- 45 Commissioning checklist
- 21 Cabinet layout
- 22 Mounting plate
- 43 Installation overview
- 46 Tandem installation overview
- 41 Cabinet layout
- 42 Mounting plate
- 48 Pendant, two-step
- 47 Operator interface, crane side
- 50 Pendant, two-step
- 49 Operator interface, crane side
- 53 Crab travel, motor 1, brake and temperature
- 51 Signals from the tandem interface, crab travel and hoist
- 52 Crab travel, power, two speeds
- 54 Crab travel, temperature monitoring
- 55 Crab travel, control, two speeds
- 56 Crab travel, limits per direction
- 59 Crab travel, motor 1, brake and temperature
- 57 Signals from the tandem interface, crab travel and hoist
- 58 Crab travel, power, two speeds
- 60 Crab travel, temperature monitoring
- 61 Crab travel, control, two speeds
- 62 Crab travel, limits per direction
- 64 Hoist, motor 1, brake and temperature
- 63 Hoist, power, two speeds
- 65 Hoist, temperature monitoring
- 66 Hoist, control, two speeds
- 67 Hoist, limits and overload
- 69 Hoist, motor 1, brake and temperature
- 68 Hoist, power, two speeds
- 70 Hoist, temperature monitoring
- 71 Hoist, control, two speeds
- 72 Hoist, limits and overload
- 73 Control transformer and control distribution
- 74 Main contactor and feeders
- 75 E-stop chain, safety relay and main contactor
- 76 Tandem feedback: crane OK and in tandem
- 77 Control transformer and control distribution
- 78 Main contactor and feeders
- 79 E-stop chain, safety relay and main contactor
- 80 Tandem feedback: crane OK and in tandem
- 81 Incoming supply and main switch
- 82 Incoming supply and main switch
- 85 Bridge travel, motor 1, brake and temperature
- 86 Bridge travel, motor 2, brake and temperature
- 83 Signals from the tandem interface, bridge travel
- 84 Bridge travel, power, two speeds
- 87 Bridge travel, temperature monitoring
- 88 Bridge travel, control, two speeds
- 89 Bridge travel, limits per direction
- 92 Bridge travel, motor 1, brake and temperature
- 93 Bridge travel, motor 2, brake and temperature
- 90 Signals from the tandem interface, bridge travel
- 91 Bridge travel, power, two speeds
- 94 Bridge travel, temperature monitoring
- 95 Bridge travel, control, two speeds
- 96 Bridge travel, limits per direction
- 100 Parts list
- 110 Device list
- 120 Wire list
- 130 Terminal diagram
- 140 Cable overview
- 150 Plug overview

## Design report

# Crane

96 pages, 226 terminals, 38 cables, 2 cranes.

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

