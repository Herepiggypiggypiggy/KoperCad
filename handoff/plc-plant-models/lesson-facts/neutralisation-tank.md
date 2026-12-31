# Neutralisation tank (DemoKind::Neutral, tab "Neutralisation tank")

## What it does
A batch of acid (pH 3) or alkaline (pH 10.7) waste water is filled into a 200 L tank, stirred and dosed with base or acid until the pH is inside 6.5..8.5 for 5 s, then discharged. Discharge outside pH 6..9 counts as an illegal discharge in the window. The switch "Alkaline feed" selects the alkaline batch.

## I/O list
| Signal | Address | Direction | Meaning |
| --- | --- | --- | --- |
| B1 low level | %IX0.0 | in | TRUE above 4 L |
| B2 high level | %IX0.1 | in | TRUE at 200 L |
| S1 start | %IX1.0 | in | start button |
| S2 alkaline feed | %IX1.1 | in | switch: feed is alkaline instead of acid |
| B3 pH probe | %IW64 | in | pH 0..14 as raw counts 0..27648 |
| Y1 inlet valve | %QX0.0 | out | feed in, 2 L/s |
| M1 base pump / M2 acid pump | %QX0.1 / %QX0.2 | out | dosing pumps, 0.01 L/s of 0.1 mol/L reagent |
| M3 stirrer | %QX0.3 | out | stirrer |
| Y2 discharge valve | %QX0.4 | out | discharge, 1.5 L/s (200 L take about 140 s) |
| H1 alarm | %QX0.5 | out | alarm lamp |

## Normal sequence (sample program)
Start fills the tank (100 s), the program doses continuously while the pH is below 4 (or above 10), then in 0.5 s pulses with a 6 s wait for the stirrer, until the pH is in range for 5 s, then it discharges (1.5 L/s, about 140 s) and is ready again. The discharge valve opens about 516 s after Start (measured on the plant: 100 s of filling, then dosing; pH 5.03 at 499 s is still treating), and the batch is complete about 140 s later. A probe that reads 1.5 too high stretches an acid batch to about 47 minutes and the 900 s alarm lights first.

## Numbers to check by hand
- pH from the charge balance: net charge N = [H+] - [OH-] mol/L, x = (N + sqrt(N^2 + 4e-14)) / 2, pH = -log10 x. N = 1e-3: pH 3.000; N = 0: pH 7.000; N = -1e-3: pH 11.000; 1e-7 mol/L of strong acid in water is pH 6.791, not 7.
- Acid feed: net +1 mol/m3. A full batch of 0.2 m3 carries 0.2 mol of excess acid. The base pump gives 0.01 L/s x 0.1 mol/L = 1e-3 mol/s, so neutralising takes 200 s of dosing (test: 200 s +-4 s, the extra volume dilutes slightly).
- The program doses 0.5 s pulses. One second of the base pump in a neutral tank adds 1e-3 mol to 0.2 m3 = 5e-6 mol/L: pOH 5.301, pH 8.699. A tank at pH 7 moves almost two pH units per second of dosing: that is why dosing is pulsed.
- The probe follows the bulk pH with tau 3 s while the stirrer runs and 40 s with it off (after 10 s: 96.4 percent stirred, 22.1 percent still).

## Faults
| Fault | Symptom | Teaching point |
| --- | --- | --- |
| pH probe reads 1.5 too high | the program doses in 0.5 s pulses only, the 900 s alarm lights while the batch is still treating (pH about 4 after 2500 s, no discharge yet); after about 47 minutes the probe says 6.5 while the water is at 5.0 and it is discharged: the illegal discharge counter goes up then | calibration and a second sensor; reading a controlled variable from one instrument |
| Base pump dead | the pump output is on but the pH never rises; the alarm lamp lights after 900 s of treatment | supervising the process result of an output, not only the output |
| Discharge valve stuck open | untreated water leaves while the tank fills | the discharge permissive must be checked by the level and the pH, with the valve position proven |

## Modelled versus estimated
Modelled: charge balance of strong acids and bases (exact for them), perfectly mixed tank, volume and charge in moles, dosing dilution, probe lag. Estimated: real waste water is buffered (carbonate, organic acids), so real curves are gentler than these; no temperature dependence of Kw (taken at 25 C); no pump or valve delays beyond 50 ms; no electrode noise. Reagent strength and pump flow are round numbers chosen so a batch fits in minutes.
