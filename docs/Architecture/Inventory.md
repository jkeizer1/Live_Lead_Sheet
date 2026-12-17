# Inventory — F3 marks to-do list

**Revision 17 — 16 Dec 2026**

## Open Questions & Decisions Needed

- [ ] Step 8 — *none yet*: grand staff — bass staff not editable on its own: one line, notes split by pitch at middle C, one rhythm for both hands; needs a voice layer per hand (open question in Editor Draft)
- [ ] Step 14 — `Space`: F3 and F5 while playing: the playhead still jumps to the left edge before the last bar on screen. F5: at the middle of the staff (half shift). F3: where a new section starts mid-page. Proposed: one rule for both, the playhead runs through every bar on screen, across section starts, then the next page starts with the next bar; in F3 check the key, tempo and cue rows when a page shows two sections. Waits on Jim's yes; F5 then no longer keeps half the strip ahead (EFS-1.7), so EFS wording and README change too. Code: first in draw, crates/render/src/screen_staff.rs
- [ ] `Alt+↑ or Alt+↓, O`: octave shifts on lead chords — some lead chords start too low, and the 8va sign adds only one octave; Alt+↑ or Alt+↓ writes the chord's shift in its brackets (vi[+P8]) and refuses more than one octave from the clef's place. Where it goes in the order: ask Jim; check how standard notation and lead sheets place such chords before proposing
- [ ] Step 12 — `Ins, Delete`: insert and delete voice layers — waits on the voice layer design (step 8)

## Built, to Try

- [ ] Step 12 — `↑, R, E on a cue line`: basic cue editing by bar: R changes the bar's first rest to the track's first cue and back; E types the bar, declaring a cue named by its message ("cc 74 value 64")

## Not Done

- [ ] Step 5 — *none yet*: cue on the cue track — not drawn, no keys
- [ ] Step 5 — *none yet*: cue sent to a voice track — not drawn, no keys
- [ ] Step 8 — *none yet*: voice layers 2 and up — not drawn
- [ ] Step 9 — `( wraps; E edits the text`: functions shown as their text
- [ ] Step 10 — *none yet*: sampled (uncoupled) line in F3 — today an extra staff with its own clef draws the rhythm applied to the source's notes, which breaks the uncoupling and leaves only the start of a track-and-hold visible; should draw two lines only, the rhythm line and the sounding line (notes, chords), each animated by its own playhead. The combined result (rhythm with the sampled values) is a playback concern, drawn as a separate staff in another colour

## Done

- [x] Step 3 — `B Y`: dynamics levels pp to ff — italic letters below the staff, between the staves of a grand staff
- [x] Step 3 — `B Y`: crescendo hairpin — below the staff, may run across bars
- [x] Step 3 — `B Y`: diminuendo hairpin — below the staff, may run across bars
- [x] Step 3 — `B Y`: dynamics row under a single staff stands below the lowest note and octave sign in view
- [x] Step 4 — `B T`: tempo change mark — metronome mark (♩ = 120, dotted note in compound time) on its own row over the first note
- [x] Step 4 — `B T`: tempo ramp (accel./rit.) — the starting mark, the word, a dashed line to the mark of the tempo it reaches
- [x] Step 4 — `T`: section tempo dialog; the section's tempo and key, and the entry's, in the left column
- [x] Step 4 — `K`: section key, from F1's key grid
- [x] Step 6 — `O`: 8va sign — music-font label, dashed line to the end of the last note under it, hook
- [x] Step 6 — `O, second press`: 8vb sign — under the staff holding its notes, clear below them
- [x] Step 6 — `O, third press`: loco — drawn where composed, even where no sign is in force
- [x] Step 7 — *none yet*: time signature where the meter changes — after the barline, after a new key signature; the bar's notes move right to make room
- [x] Step 11 — `B /`: one-bar repeat sign `| % |` — plays the bar before it again, drawn as the sign; R writes it out; no chord symbol over a lead bar written so
- [x] Step 12 — `Ins, Delete`: insert and delete a section's cue lines, shown as rows above the voice tracks, each bar as played
- [x] Step 13 — *none*: meter marks on the lead line read and played, any meters mixed; meter_control track dropped from the reader, F6 and Ins
- [x] Step 13 — `B M`: meter change from a bar, as a meter mark on the lead line, fitting the composed music (Meter Change Heuristic)
- [x] Step 13 — `B M Add meter, Drop meter`: meter pattern (4/4 then 3/4, in turn) on a meter mark or a section's meter; time signatures drawn once, side by side, where the pattern starts
- [x] Step 13 — `S, N`: meter pattern in the new section and section settings forms ("Then, in turn")
- [x] Step 7 — *none*: time signatures smaller and thinner; after an opening repeat sign they stand after its dots
- [x] Step 14 — `Space`: F3 while playing: the playhead runs to the last bar in view, then the next page of the section turns in
- [x] `~`: tie inside a bar — curve, away from the stem
- [x] `~ on the bar's last note`: tie across a barline — curve to the next bar's note
- [x] `_`: legato slur over a run — curve over the run
- [x] `> or A`: accent — sign at the note
- [x] `> or A, second press`: marcato — sign above the staff
- [x] `'`: staccato — dot at the note
- [x] `<`: softer note — < at the note
- [x] `<, second press`: still softer note — << at the note
- [x] `F6 studio pane: seven velocity rows`: velocity range per track (6 to 121 unless given); accent half way to the maximum, marcato at the maximum, softer and still softer toward the minimum
- [x] `none (studio velocity line)`: studio mark velocities used only at mf; the loader and F6 refuse a velocity outside the range or out of order
- [x] `B %, B + / B −`: repeat drawn once with signs and bracket
- [x] `B %, B + / B −`: two repeats side by side
- [x] `none (E to type /:q)`: / repeats the chord before
- [x] `Alt+↑ / Alt+↓`: chord an octave up or down
- [x] `meter picker (C and CC)`: common time C and cut time ¢ drawn as their signs
- [x] `E`: a short bar filled with rests, an over-full one held; the refusal shown under the field
- [x] *none*: an entry played several times drawn once (×3, and 2 of 3 while playing)
- [x] *none*: thirty-second rests and flags
