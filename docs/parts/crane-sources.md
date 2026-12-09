# Crane example: catalogue part sources

Values in `crates/novo-parts/catalog/starter.json` for the crane parts. The Siemens sites could not be
reached from the cloud, so each value comes from a Siemens data sheet (copies hosted by Mouser, RS or
Mercateo) of the exact article or, where none was reachable, of a sibling article with the same housing.
Coil power consumption and auxiliary contact types are not copied where the exact data sheet was not seen.

| Article | Values | Data sheet used |
| --- | --- | --- |
| 3RT2016-1AH02 | 9 A AC-3, 4 kW, 690 V, 0.9 W loss, 45 x 57.5 x 73 mm, -25..+60 C, 48 V AC coil, 1 NC | sibling 3RT2016-2AP01 (loss, ambient; RS), sibling 3RT2018-1AD02 (screw terminal housing, Mouser); 48 V coil and 1 NC from the Buerklin listing of the article |
| 3RT2018-1AH02 | 16 A AC-3, 7.5 kW, 3 W loss, 45 x 58 x 73 mm, 1 NC | sibling 3RT2018-1AD02 (42 V AC coil), Mouser |
| 3RT2026-1AH00 | 25 A AC-3, 11 kW, 5.7 W loss, 45 x 85 x 97 mm, -25..+60 C | sibling 3RT2026-1AG20 (110 V AC coil), Mouser |
| 3RV2011-1KA10 | 9..12.5 A, 100 kA at 400 V, 9.25 W loss, 45 x 97 x 97 mm, 690 V | data sheet of 3RV2011-1KA10-0BA0 (special type), Mouser |
| 3RV2011-1GA10 | 4.5..6.3 A, 100 kA at 400 V, 45 x 97 x 97 mm | housing and breaking capacity from 3RV2011-0GA10 and -1KA10 data sheets; loss 5 W marked (estimate) |

Not yet replaced: 2-pole MCB (5SY6206-7 data sheet not seen, only a 5SL6 sheet), motor, rectifier, radio parts,
drive, relays: no manufacturer data sheet was reached.
