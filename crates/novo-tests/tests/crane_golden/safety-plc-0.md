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
- 21 Pendant, two-step
- 20 Operator interface, crane side
- 23 Crab travel, motor 1, brake and temperature
- 22 Crab travel, power, two speeds
- 24 Crab travel, temperature monitoring
- 25 Crab travel, control, two speeds
- 26 Crab travel, limits per direction
- 28 Hoist, motor 1, brake and temperature
- 27 Hoist, power, two speeds
- 29 Hoist, temperature monitoring
- 30 Hoist, control, two speeds
- 31 Hoist, limits and overload
- 32 Control transformer and control distribution
- 33 Main contactor and feeders
- 34 E-stop chain, safety relay and main contactor
- 35 Status contacts for the radio receiver or the safety PLC
- 36 Safety PLC supply and monitored control feed
- 37 Safety outputs: E-stop feed, safe torque off, hoist stop relay pairs
- 38 Safety inputs
- 39 Feedback of safety contactors and overload trips
- 40 Channel separation of the safety wires
- 41 Incoming supply and main switch
- 43 Bridge travel, motor 1, brake and temperature
- 44 Bridge travel, motor 2, brake and temperature
- 42 Bridge travel, power, two speeds
- 45 Bridge travel, temperature monitoring
- 46 Bridge travel, control, two speeds
- 47 Bridge travel, limits per direction
- 50 Parts list
- 60 Device list
- 70 Wire list
- 80 Terminal diagram
- 90 Cable overview
- 100 Plug overview

## Design report

# Crane

47 pages, 109 terminals, 16 cables, 1 cranes.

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

## Open points

None.

