# Fabrieksbouwer: een hele locatie

Zet machines op een plattegrond, verbind ze met voeding, besturing, netwerk en product, en laat KoperCAD de installatie teruglezen. Te vinden onder **Simulate > Site > Factory builder**. De knoppen in het programma zijn Engelstalig; hieronder staan ze zoals je ze ziet.

Elk getal in het locatierapport is een **planningswaarde** uit de gegevens van de machines. Het is bedoeld om keuzes te vergelijken en gaten te vinden. Het vervangt geen berekening, inspectie of validatie van een veiligheidsfunctie.

## Een locatie bouwen

- **Start from a template**: kies een voorbeeld (waterzuivering, voedingsmiddelen, magazijn, houtbewerking, recycling en meer). Machines, ruimtes, verbindingen en noodstop staan er meteen.
- Of klik links op een machine en daarna op de plattegrond. **Add area** maakt een ruimte.
- Verbind twee machines door op een poort van de ene en dan op een poort van de andere te klikken.
- **Show on the plan** toont alles, of alleen voeding, besturing, netwerk of proces.
- **3D walk** toont de locatie van boven, laat je er op ooghoogte doorheen lopen of geeft een rondleiding langs de machines.

## Gaten bedraden

**Site report > Wire the gaps** somt op wat nog niet verbonden is: een voeding met de juiste spanning, een startcommando en terugmelding op een PLC, de bus en de noodstop. Pas een regel toe of alles, en controleer het tegen je ontwerp.

## Het locatierapport

| Pagina | Wat je ziet |
| --- | --- |
| Load balance | Vermogen per verdeler en afgaande groep, en machines zonder voeding |
| Cable schedule | Alle kabels met lengte, doorsnede of aderaantal en spanningsverlies |
| Single line | Eendraadschema van de locatie (SVG) |
| Throughput | De bottleneck per lijn en wat een snellere machine oplevert |
| Energy | kWh per dag en per jaar, per machine en per product |
| Cost | Kostenraming met alle gebruikte prijzen, die je kunt aanpassen |
| I/O list | Elk PLC- en decentraal kanaal met een voorgesteld adres |
| Bus layout | Stations, voorgestelde IP-adressen en kabellengtes |
| Cause and effect | Wat elke stop en vergrendeling met elke machine doet, en wat ontbreekt |
| Test sheets | Een inbedrijfstelplan om af te vinken of te printen |
| What if | Wat stilvalt als een machine of kabel uitvalt |
| Variants | Bewaar de kengetallen, wijzig de locatie en vergelijk |

## Meenemen

De meeste pagina's slaan CSV op. **Save site dossier** zet alle rapporten in een printbare pagina. **Save layout drawing** schrijft de plattegrond als DXF of SVG.
