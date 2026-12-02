**QA gate: FAIL** (101 run(s), 20 failed, 22 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 100-cabinet-emc-left-out | - | pass |
| 11-emc-check | pass | pass |
| 141-emc-quiet-cabinet | pass | pass |
| 150-emc-field-plate | FAIL F-004 F-005 | - |
| 150b-emc-field-plate-1920 | - | FAIL F-006 F-007 |
| 151-emc-field-3d | pass | pass |
| 152-emc-field-check-window | pass | pass |
| 154-emc-net-classes-schematic | pass | - |
| 155-emc-net-classes-schematic-1920 | - | pass |
| 156-emc-cable-card | pass | - |
| 157-emc-cable-card-1920 | - | pass |
| 1584-emc-filter-needs-wiring | FAIL F-016 F-017 F-018 | FAIL F-019 F-020 F-021 |
| 1599-3d-panels-audit | pass | pass |
| 161-emc-bonding-3d-1366 | pass | - |
| 162-emc-bonding-3d-1920 | - | pass |
| 163-emc-bonding-plate | pass | - |
| 164-emc-bonding-plate-1920 | - | pass |
| 165-emc-shields-plate | pass | - |
| 166-emc-shields-plate-1920 | - | pass |
| 1868-emc-cable-leakage | pass | pass |
| 1869-emc-pigtail-computed | pass | pass |
| 18900-enclosure-spec-wide-emc | pass | pass |
| 200-learn-emc-net-classes | pass | pass |
| 201-learn-emc-on-the-plate | pass | pass |
| 205-learn-emc-fix-it | pass | pass |
| 216-emc-preview-panel-width | pass | - |
| 217-emc-preview-panel-width-1920 | - | pass |
| 220-emc-fixit-preview-bonding | pass | pass |
| 221-emc-fixit-preview-light | pass | pass |
| 222-emc-fixit-preview-pigtail | FAIL F-047 F-048 F-049 F-050 | FAIL F-051 F-052 F-053 F-054 |
| 260-3d-empty-wire-heat-and-emc-hint | pass | pass |
| 300-emc-unplaced-findings-marked | pass | - |
| 301-emc-unplaced-findings-marked-1920 | - | pass |
| 411-emc-plate-unavailable-and-spots | pass | pass |
| 412-emc-example-motor-tag-inside-frame | pass | pass |
| 420-emc-fixit-cable-card-preview-light | FAIL F-055 F-056 | - |
| 421-emc-fixit-cable-card-preview-light-1920 | - | FAIL F-057 |
| 430-emc-fixit-route-another-duct | pass | pass |
| 431-emc-fixit-route-another-duct-one-duct | pass | pass |
| 432-emc-fixit-route-another-duct-light | pass | pass |
| 440-emc-fixit-before-after-3d | pass | pass |
| 441-emc-fixit-before-after-plate | pass | pass |
| 442-emc-fixit-before-after-light | pass | pass |
| 443-emc-fixit-before-after-shield-3d | pass | pass |
| 450-emc-fixit-keep-clear | FAIL F-075 F-076 F-077 | FAIL F-078 F-079 F-080 |
| 451-emc-fixit-keep-clear-refused | pass | pass |
| 452-emc-fixit-keep-clear-light | FAIL F-083 F-084 F-085 | FAIL F-086 F-087 F-088 |
| 460-emc-fixit-move-device | FAIL F-089 F-090 F-091 | FAIL F-092 F-093 F-094 |
| 461-emc-fixit-move-device-light | FAIL F-095 F-096 F-097 | FAIL F-098 F-099 F-100 |
| 470-emc-fixit-move-out-of-field | FAIL F-101 F-102 F-103 | FAIL F-104 F-105 F-106 |
| 471-emc-fixit-move-out-of-field-light | FAIL F-107 F-108 F-109 | FAIL F-110 F-111 F-112 |
| 480-emc-door-hinge | pass | pass |
| 481-emc-door-hinge-light | pass | pass |
| 490-emc-record-files | pass | pass |
| 491-emc-record-buttons-light | pass | pass |
| 605-hostile-empty-cabinet-simulations | pass | pass |
| 7392-help-popups-emc-bench | pass | pass |
| 9511-emc-triangles-popover-1366x768 | pass | - |
| 9512-emc-triangles-popover-1920x1080 | - | pass |
| 96-3d-emc | pass | pass |
| 97-cabinet-emc | pass | pass |

Blocking findings:

- F-004 S3 (Cabinet, 1366x768): `Magnetic field of the drawn currents` not on screen
- F-005 S3 (Cabinet, 1366x768): `a model` not on screen
- F-006 S3 (Cabinet, 1920x1080): `Magnetic field of the drawn currents` not on screen
- F-007 S3 (Cabinet, 1920x1080): `a model` not on screen
- F-016 S3 (Cabinet, 1366x768): `not drawn yet and filters nothing` not on screen
- F-019 S3 (Cabinet, 1920x1080): `not drawn yet and filters nothing` not on screen
- F-048 S3 (Cabinet, 1366x768): `set to a pigtail of` not on screen
- F-052 S3 (Cabinet, 1920x1080): `set to a pigtail of` not on screen
- F-055 S3 (Schematic, 1366x768): `Shield core added` not on screen
- F-057 S3 (Schematic, 1920x1080): `Shield core added` not on screen
- F-075 S3 (Cabinet, 1366x768): `edge to edge` not on screen
- F-078 S3 (Cabinet, 1920x1080): `edge to edge` not on screen
- F-083 S3 (Cabinet, 1366x768): `edge to edge` not on screen
- F-086 S3 (Cabinet, 1920x1080): `edge to edge` not on screen
- F-089 S3 (Cabinet, 1366x768): `not heat, airflow` not on screen
- F-092 S3 (Cabinet, 1920x1080): `not heat, airflow` not on screen
- F-095 S3 (Cabinet, 1366x768): `not heat, airflow` not on screen
- F-098 S3 (Cabinet, 1920x1080): `not heat, airflow` not on screen
- F-101 S3 (Cabinet, 1366x768): `modelled field there` not on screen
- F-104 S3 (Cabinet, 1920x1080): `modelled field there` not on screen
- F-107 S3 (Cabinet, 1366x768): `modelled field there` not on screen
- F-110 S3 (Cabinet, 1920x1080): `modelled field there` not on screen
