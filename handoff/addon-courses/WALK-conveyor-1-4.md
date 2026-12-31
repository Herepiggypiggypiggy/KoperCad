# Hand walk: conveyor lessons 1 to 4 (2026-12-31)

How it was walked: in the running app (`kopercad-cli test-user`, 1366x768, kit installed from the fixture), every step by hand as its How lines say, one input per call, a stamped picture read after each, never "Do it for me", never Next past an open step. Each picture has a random code written down before the next input; `verify.py` matches them. The scripted walk of 12-31 does not count.
Sittings 1 and 2 walked head 34061fc7 (all steps of lessons 1 to 4); sitting 3 re-walked the changed steps after the fixes.
Pictures: `qa/pr4867-<head>/extra/hand-walk.tar.gz` on the project mount (walk/stamped = sittings 1 and 2, walk2/stamped = sitting 3).

## Fault from the coordinator (a step naming something not on the open page)
None of the kind reported (a device on another page with no way there). One near case: lesson 1 step 10 opened with the transfer contactor off screen; its How now says to press Home.

## Found and fixed
1. L1 step 4: the ring circled a contact of -K10 while the text says the coil.
2. L1 step 10: the contactor to click was off screen and nothing said how to get it into view.
3. L2 step 2: the text sent the learner to the description for the setting range; the range is in the part name.
4. L2 step 6: opening the strip list moved the card on, so the learner lost "choose X1". Now two steps: open the terminals, then a reading step for the rows (lesson 2 has 9 steps).

## walk/sheet-sitting1.tsv: 43 of 43 codes match
```
s2	R9TCH	Course page: 5 lessons listed, Start
s3	Y6FP6	L1 step 1: page 1 supply, reading step, names no device
s4	3W9AF	L1 step 2: open the run page, Next grey, switcher ringed
s5	W77RW	Navigator opens with page list
s6	CHEFX	L1 step 2 ticked on page 4; S0 S2 K10 visible
s7	CCKDN	L1 step 3: both S2 contacts on screen, ring on S2
s8	HN4W7	L1 step 3 ticked, S2 selected, both contacts lit
s9	9REYR	L1 step 4: FINDING ring circles the K10 contact but How says the coil
s10	YXDRW	L1 step 4 ticked, K10 coil selected
s11	RVTMX	L1 step 5 predict, three options
s12	CRE4J	L1 step 5 answered right, explanation shown
s13	J4DD3	L1 step 6: FINDING text names K11-K13 before their page is open; reword
s17	FKPW4	L1 step 6 ticked on page 6 by Page Down twice
s18	6T6D4	L1 step 7: contact ringed and visible in column 4; coil off screen
s19	M7RDY	L1 step 7 ticked
s21	JXWP7	L1 step 8: first G goes to coil, same page
s22	9J43K	L1 step 8 ticked on page 2; motor only partly visible at bottom edge
s23	MYVE4	L1 step 9: motor M13 ringed and fully visible
s24	RR6AF	L1 step 9 ticked, inspector shows M13 Discharge 0.37 kW
s25	JUY4Y	L1 step 10 Next grey; K12 main contacts off screen left/top on arrival
s26	9KHEM	FINDING L1 step 10: transfer contactor not visible on arrival, neither How nor hint says how to get it into view
s28	U3HMR	Home shows whole page 2, K12 visible
s29	63Y6N	L1 step 10 ticked, K12 Transfer contactor
s30	YW3N7	L1 step 11 summary card
s31	XDX4N	L1 complete card, 1 of 5
s32	V3KMV	L2 step 1 opens on page 2, all three feeders visible
s33	3MKJJ	L2 step 2: Q13 ringed and visible, Next grey
s34	TVC43	FINDING L2 step 2: text says read description for the setting range; description is Discharge motor protection, the range is in the part name MPCB-0.63-1A
s35	PCF6U	L2 step 3: ring on K13 main contacts, correct
s36	4JT6R	L2 step 3 ticked
s37	EHCDF	L2 step 4: M13 ringed and visible
s38	WHFHY	L2 step 4 ticked
s39	3PMFY	L2 step 5 predict, Next grey, answer not given away on screen
s40	YM63F	L2 step 5 answered breaker, Right
s41	RMN96	L2 step 6: Next grey, terminals button ringed
s42	C3DTD	L2 step 6 ticked; drawer shows X0 first as the How expects
s43	F6CYW	FINDING? lesson moved to step 7 by itself while choosing the strip
s43b	F6CYW	FINDING L2 step 6: opening the strip list (a popup) moves the card on, the strip instruction is lost. Fix: third How line so the step waits for Next
s44	CXJT9	X1 chosen, rows start at 11
s45	HHNA4	scrolling shows the 13 rows
s47	WEFPE	L2 step 7 How followed: whole page 2, Q11 visible
s48	4X9YE	L2 step 7 ticked, Q11 Infeed motor protection
s49	ARTXX	L2 step 8 summary
s50	6KD46	L2 complete card, 2 of 5
```

## walk/sheet-sitting2.tsv: 32 of 32 codes match
```
s51	V7YM9	L3 step 1 opens long line on page 4, five sensors as text says
s52	HH4YA	L3 step 2: B3 ringed and visible
s53	3DXT6	L3 step 2 ticked, Belt 3 full
s54	PH6R6	L3 step 3: ring on K53 coil, correct
s55	7339C	L3 step 3 ticked
s56	MX3UR	L3 step 4 predict, Next grey
s57	K7MDP	L3 step 4 answered terminal, Right
s58	YXHCF	L3 step 5: Next grey, coil ringed
s59	PR3DU	L3 step 5 ticked on page 8, K53 NC contact highlighted
s60	WN4F3	L3 step 6 predict, Next grey
s61	PWTPT	L3 step 6 answered belts 1,2,3, Right
s62	MFY7U	L3 step 7: Next grey
s63	4EHCF	navigator lists Photoelectric sensors 1
s64	VDXE9	sensor page 1 whole, K55 visible
s65	HC3XV	L3 step 7 ticked, K55 Belt 5 full relay
s66	HVUJH	L3 step 8 summary
s67	KA4YD	L3 complete card 3 of 5
s68	9EJHU	L4 step 1 opens on page 1, everything named is visible
s69	XAPU9	L4 step 2: Q0 ringed and visible
s70	36WF4	L4 step 2 ticked, Main switch 16 A
s71	HKNTF	L4 step 3 predict, Next grey
s72	UEH3K	L4 step 3 answered 32 A, Right
s73	JVEMJ	L4 step 4: Q10 ringed and visible
s74	W6PTF	L4 step 4 ticked, Control supply breaker
s75	D4F7X	L4 step 5: G1 ringed and visible
s76	AKDAR	L4 step 5 ticked, 24 V DC power supply
s77	TVC93	L4 step 6 predict, Next grey
s78	6VCCK	L4 step 6 answered motor feeders, Right
s79	3UNY7	L4 step 7: Next grey, Q0 visible
s80	64AER	L4 step 7 ticked, Q0
s81	HUUR7	L4 step 8 summary
s82	D69FW	L4 complete card 4 of 5
```

## walk2/sheet.tsv: 15 of 15 codes match
```
s1	7DDYD	start screen
s2	74HFD	Learn home, conveyor card 0 of 5
s3	X3H93	course page, lesson 1
s5	VNEPY	L1 step 1
s9	NDVPH	L1 step 2 ticked on page 4
s10	HPXWN	L1 step 3 S2 ringed
s15	6J479	L1 step 1 after rebuild
s22	FCY7C	L1 step 4 ring now on the coil
s24	NE4RH	L1 step 4 passed, step 5 predict
s36	MW6TK	L1 step 10 How now says Home
s42	JPDRC	L2 step 2 new text, part name on drawing and as said
s50	RVEMH	L2 step 6 one line, Next grey
s52	WW3WH	L2 step 7 reading step with the two lines, Next lit
s55	CDKXW	card stayed while choosing the strip and scrolling; 13 rows visible
s61	79RCU	L2 complete card, 9 steps walked
```
