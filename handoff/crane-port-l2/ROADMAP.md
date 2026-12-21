# Crane configurator port, lane L2: sizing and maker tables

1. [done, PR pending] Table rows with a source feed the drive design; explain values show their table row (L2a).
2. Motor tables (travel and hoist motors, rated and starting current) from public maker catalogues, with the motor picker filtered by drive kind.
3. Hoist model tables (series, size, duty group, speed) and hoist to motor map.
4. More maker families: Siemens 3RT/3RV/Sinamics rows beside the Schneider rows; brake rectifier modules; PTC relays.
5. Editable factor file in the app (today: the kit rule file `crane-drive.rules.toml`) and the explain pane in the Crane workspace (lane L1/L5 hosts it).
6. Validation: more hand calculations per drive kind, golden design report.
