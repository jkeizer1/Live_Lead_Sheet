# Live Lead Sheet — Meter Change Heuristic

Revision 4 — 16 Dec 2026 (the dialog's meter patterns: Add meter, Drop meter)

Revision 3 — 16 Dec 2026 (a change reaches to the next meter mark; later marks stay)

Revision 2 — 16 Dec 2026 (Q1 to Q3 closed: any meters, a change reaches to the section's end or the repeat's, meter marks on the lead line)

Revision 1 — 16 Dec 2026 (first proposal, for review)

How the section editor (F3) changes the meter of bars that already hold
music. The musician sets the new meter with B M; the software fits every
line of the affected bars to the new bar length as its best guess, and the
musician then edits from there. Without this, a meter could only be set
while a section holds nothing but rests, which makes meter changes
unusable once music is composed.

This specification uses the song notation (Song Notation, "Meter marks
on the lead line") and the section editor's keys (Editor Keys Cheat
Sheet, F3).

## 1. B M: the meter dialog

B M opens a dialog for the selected bar. It shows the meter, or meter
pattern, in force in that bar, and lets the musician choose the new meter:
any upper figure over any lower figure, or C or ¢.

For a meter pattern (Song Notation, "Meter patterns"), Add meter adds a copy
of the chosen meter at the end of the pattern, ready to change; Drop meter
takes the chosen one out while more than one is left. The
row "Meters in turn" lists the pattern; ← → on that row choose the meter
the figures change. A pattern is written in figures. On the section's
first bar, Accept changes the section's own `meter` instead of writing a
mark.

Accept writes a meter mark at the start of the bar on the lead line (Song
Notation, "Meter marks on the lead line") and fits the bars (section 2).
The new meter holds from that bar to the next meter mark, or to the end of
the section when there is none. When the bar is inside repeat signs, it
holds to the repeat's last bar at most, and a mark at the first bar after
the repeat brings back the meter in force before the change.

Remove takes the bar's meter mark off; the bars it governed take the
meter in force before it, and are fitted the same way. Cancel changes
nothing. The change is one edit: unsaved until Save, and U undoes all of
it.

## 2. Fitting the bars

**Each bar is fitted on its own.** Notes never move across a barline:
phrases stay in the bars they were composed in, and the result is
predictable. A bar whose length does not change keeps its notes as
composed; only its beaming and counting follow the new meter (6/8 to 3/4
is the same length).

**A bar that gets longer** (4/4 to 5/4):

- On the lead's chord line, the last chord is held into the new beats: the
  harmony continues; no chord is invented.
- On every other line, rests on the beat fill the new beats.

**A bar that gets shorter** (4/4 to 3/4):

- Elements that start at or after the new end of the bar are dropped.
- An element that crosses the new end is shortened to the longest value
  that can be written and fits; rests on the beat fill what is left.
- On the lead's chord line, the same: chords past the new end are dropped
  and the last chord kept is held to the new end.

**The section's other lines follow the same rules:**

- Dynamics line: a level that would fall past the new end moves to the
  bar's last beat; a hairpin that crossed the old end is cut at the new
  end.
- Cue line: a cue past the new end moves to the bar's last beat.
- Tempo marks stay where they are: they always stand on a bar's first
  beat.

**The musician is told what changed.** The message names the bars whose
notes were changed, so the musician knows which guesses to check.

## 3. Examples

- 4/4 to 5/4, bass `| C2:q C2:q G2:q G2:q |` becomes
  `| C2:q C2:q G2:q G2:q r:q |`; lead `| I:h V:h |` becomes `| I:h V:h. |`.
- 4/4 to 3/4, bass `| C2:q C2:q G2:q G2:q |` becomes
  `| C2:q C2:q G2:q |`; a whole note `C4:w` becomes `C4:h.`.
- 6/8 to 3/4: the notes stay; the bar is beamed in quarter notes.

## Open questions

**Q1 (CLOSED, Jim, 16 Dec 2026):** May the meters of a section mix
beats and lower figures?
- **Conclusion:** yes, option (b). A section may mix any meters; its
  tempo counts the beat of its first meter.
- Context: Song Notation, "Meter Control", requires every meter of a
  pattern to have the same beat and the same lower figure, and forbids
  mixing compound and simple meters. Real music does mix them: 4/4 with
  one bar of 7/8, 3/4 with a bar of 6/8.
- Found: the rule exists so that one tempo counts one beat through the
  section.
- Options: (a) keep the rule; B M then refuses such a meter and says why.
  (b) drop it; the tempo counts the beat of the section's first meter, as
  the composition's starting tempo already counts the beat of its starting
  meter.
- Recommendation (Claude): (b).
- Raised: Claude, proposing B M, 16 Dec 2026.

**Q2 (CLOSED, Jim, 16 Dec 2026):** How far does a change made with
B M on one bar reach?
- **Conclusion:** from the selected bar to the next meter mark, or to the
  end of the section when there is none; later marks stay. When the bar
  is inside repeat signs, the change reaches to the repeat's last bar at
  most, and the bars after the repeat go back to the meter in force before
  the change.
- Options: (a) this bar only; (b) from this bar to the end of the
  section; (c) a repeating pattern from this bar (4/4 then 5/4 again and
  again); (d) the dialog offers all three.
- Raised: Claude, proposing B M, 16 Dec 2026.

**Q3 (CLOSED, Jim, 16 Dec 2026):** Where does the section's meter
pattern live in the song file?
- **Conclusion:** in the lead line, and the `meter_control` track type is
  dropped. The meter is written in place, in the bar where it changes, as
  a tempo mark is.
- Context: today a pattern is a line of a separate `meter_control` track.
  That track sends no MIDI and has no port; it exists only to hold the
  pattern, and a song without one cannot have a pattern.
- Options: (a) a line of the lead track with its own role, as a dynamics
  line is (`line "Keys"  meter  | mp [4_4 5_4] |`), and no
  `meter_control` track type; (b) keep the `meter_control` track.
- Recommendation (Claude): (a). F3 shows the meter only as time
  signatures on the staves, as standard notation does.
- Raised: Jim and Claude, 16 Dec 2026.
