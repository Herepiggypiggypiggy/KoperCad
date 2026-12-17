# Bottle filling line

Infeed and outfeed belts, a capper and a labeller on direct-on-line starters, the filler pump on a frequency
drive with a screened motor cable, and a PLC (CPU, 32 digital inputs, 8 digital outputs, 4 analog inputs) with the
field wiring on terminal strips. Ten pages: supply and 24 V, belts and capper, filler drive, emergency stop signal
and drive command, PLC and cards, four input pages, digital outputs, analog inputs. Every channel is a channel
symbol of its card, so the I/O list (address, signal, terminal) is read from the drawing.

Built from this spec folder (`kopercad-cli example build examples/bottle-filling-line out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre, example
gallery, "Bottle filling line (example)".

Simulation: `walkthroughs/estop-and-motor-protection.json` checks the emergency stop relay in Simulate.
`plc/program.st` is a Structured Text program for this I/O list (auto, start, stop, protections, air and tank
level, fill cycle per bottle); open it in Live, PLC program. The test `tests/plc_programs.rs` runs it against the
drawing: inputs are read through the drawn channels, outputs are checked per address.

Limits: illustration only. The drawing has no hardware stop circuit: the emergency stop is a PLC signal, which is
not a safety design. Ratings, cable lengths and the 400 V / 10 kA supply are planning values; heat figures are
estimates. Parts are generic planning articles with their reason in `devices.toml`; the terminal blocks are
Phoenix Contact UT 2,5. The enclosure is derived from the parts.
