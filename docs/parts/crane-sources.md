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
| 3UG4513-1BR20 | 22.5 x 92 x 91 mm, 3 x 160..690 V AC, 2 changeover contacts, 690 V insulation | data sheet of 3UG4513-1BR20 (Online Components copy); loss and ambient not stated there, kept as (estimate) |
| Pilz 777313 (PNOZ X3P) | 24..240 V AC/DC, 3 NO safety + 1 NC auxiliary, 45 x 94 x 121 mm, -20..+55 C, 5 VA AC / 2.5 W DC | Pilz PNOZ X3P data sheet (manualmachine copy); loss is the DC figure, marked (estimate); the PNOZ X2.8P is 24 V AC/DC only, so the 24..240 V version covers the 48 V supply |

Not yet replaced: 2-pole MCB (5SY6206-7 data sheet not seen, only a 5SL6 sheet), motor, rectifier, radio parts,
drive: no manufacturer data sheet was reached; the 48 V AC interposing relay (2 changeover) has no matching part that keeps its symbol.

## The same rows in the crane kit

`addons/crane-kit/pack/data/parts/crane.parts.toml` (K7) carries these seven rows for the crane kit add-on. The add-on reader asks
for a source on every value, so the values the starter catalogue left unmarked got one: numbers from the same data sheet as the
values beside them are `maker_datasheet`; the coil voltage, auxiliary contacts, mounting and input range, which were read off the
order number or a shop listing and not off a data sheet, are `typed`. Core keeps its own copies until the crane parts leave core (K10).
