# Inventory — F3 marks to-do list

**Revision 23 — 24 Dec 2026** (Open question Q1: key help across F1 to F5, added)

**Revision 22 — 23 Dec 2026** (Item 22: the other F3 dialogs follow EFS-5.18, added)

**Revision 21 — 23 Dec 2026** (Item 21: a hidden line takes no edits, added)

**Revision 20 — 23 Dec 2026** (Item 20: deleting a track still in use, added)

**Revision 19 — 20 Dec 2026** (Item 10: edits heard while playing, done)

**Revision 18 — 20 Dec 2026** (Item 9: live muting, deferred)

## Open Questions & Decisions Needed

- [ ] Step 8 — *none yet*: grand staff — bass staff not editable on its own: one line, notes split by pitch at middle C, one rhythm for both hands; needs a voice layer per hand (open question in Editor Draft)
- [ ] `Alt+↑ or Alt+↓, O`: octave shifts on lead chords — some lead chords start too low, and the 8va sign adds only one octave; Alt+↑ or Alt+↓ writes the chord's shift in its brackets (vi[+P8]) and refuses more than one octave from the clef's place. Where it goes in the order: ask Jim; check how standard notation and lead sheets place such chords before proposing
- [ ] Step 12 — `Ins, Delete`: insert and delete voice layers — waits on the voice layer design (step 8)
- [ ] **OPEN_QUESTION Q1 (2026-12-24, after 18:04):** How does the musician find the keys available at the moment, across F1 to F5?
    - Context: Jim used the program on 24 Dec 2026 and found the key bindings hard to use across the F screens. F3 has the most keys. The Editor Keys Cheat Sheet has grown very long, with F3 in its middle.
    - Options raised by Jim:
        - a new tab on the right showing the keys available in the current operation;
        - F12 raising a panel over the libraries.
    - Points to settle:
        - What chooses the list: the F screen, or the current operation (a note selected, a cue line selected, a dialog open, B or S waiting for its next key). A list for each F screen is still long for F3.
        - Where the panel sits: a tab stays in view but takes room from the libraries; an F12 panel comes and goes but covers them.
        - Where the rows come from: the table the key handling uses, so the panel cannot drift from the keys.
    - Jim: needs careful design. Existing issues come first.
    - Raised in chat, 24 Dec 2026.

## Built, to Try

- [ ] Step 12 — `↑, R, E on a cue line`: basic cue editing by bar: R changes the bar's first rest to the track's first cue and back; E types the bar, declaring a cue named by its message ("cc 74 value 64"). Jim: found that dialog needs redesign (ground up).


## Not Done

- [ ] Step 5 — *none yet*: cue on the cue track — not drawn, no keys
- [ ] Step 5 — *none yet*: cue sent to a voice track — not drawn, no keys
- [ ] Step 8 — *none yet*: voice layers 2 and up — not drawn
- [ ] Step 9 — `( wraps; E edits the text`: functions shown as their text
    - Future work, to revisit. The notes of a fit function or euclid need a mark on the staff showing they are inside the function. Jim's suggestion: a dotted or dashed ellipse round the grouped notes, where the eye is focused. Not a line above the staff. A triplet already has its curve with the 3.
    - Needed first: F3's view of a line must know which notes belong to which function. Today it only knows that a note has a triplet length.
    - EFS (the bullet on how a function is rendered) still says a function other than trp is rendered as its text; it changes when this is decided.
- [ ] Step 10 — *none yet*: sampled (uncoupled) line in F3 — today an extra staff with its own clef draws the rhythm applied to the source's notes, which breaks the uncoupling and leaves only the start of a track-and-hold visible; should draw two lines only, the rhythm line and the sounding line (notes, chords), each animated by its own playhead. The combined result (rhythm with the sampled values) is a playback concern, drawn as a separate staff in another colour
    - See VolcasDec19.song for a song with many tracks.
    Track: "VSample_Track1", elements 5 to 5 selected`
    - this new updown scroll marker should appear both on the lower right and left corners of the F3 edit pane
- [Waiting for details] Item — Revision to Cue Line placement in F3
    - Today they are at the top of the F3 window (intention was to see them together).
    - Observed - they are related to one or more tracks that share the same MIDI port
- [ ] **Item 12** Copy and Paste does not work on cue lines
    >05:18:06 UTC  Problem: That key edits notes. Select a line of notes first: Up or Down.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec22/VolcasDec22.song
    Screen: F3 Section Editor
    Section: "S1Arp" (as it plays, entry 3 of 3), time through 1
    Bars selected: 1 to 1 of 2 as played
    Track: "VolcaFM", elements 1 to 1 selected
- [defer till Cue UI redesign] **Item 13** Dialog Box to edit cues does not allow for more than one cue on a rhythm beat
    - For example at the same moment to change more than one cc on beat 1
- [defer til Cue UI redesign ] **Item 15** The Cue Lines need their own display of notes and durations (and the whole cue edit dialog must be designed again with functionality and Ux in mind)
    - Currently the edit box selects the placement by the At line beat 1 2 3 4 . e + a
    - This is inconsistent with how values are placed compared to voice lines (it should be the same)
    - In addition the key line selected note is highlighted which is a visual indicator that indicates it is selected; however
      when the row of a cue line is actually selected the key line note is in conflict (selection can not be highlighted in two places in conflict)
    - Each time there is a cue that overlaps in time there would be a ledger line added
        - Initial display: 1 ledger line with a full rest
        - Add a cue - to that line, rests and notes change in the standard way, the note carries the data for the name,cc,value - a way must
          be found to display a compact view of the cue name and value associated with the rhythm element, which might be shorter than any text
            - explore options
- [defer until I can reproduce it reliably ] **Item 16** S1Arp section, bar two. The first note is not always played by the Volca FM.
    - It is unclear if this is the Volca FM or whether something like the cues on beat 1 are interfering with note - ons.
    - Needs triage to find cause
- [ ] **Item 20** Deleting a track that a section still uses (F6, Shift+Delete)
    - Today the delete is refused: "Remove the song's use of the track, then retry".
    - Q13 in `Cue_Spec.md` (closed 23 Dec 2026): deleting something in use warns that uses exist, then deletes them on confirmation, with no list of each use.
    - To decide: whether the track delete follows Q13, so that on confirmation the track goes with its lines in every section.
    - Raised 23 Dec 2026, kept apart from the cue work.
- [ ] **Item 21** A hidden line (H in F3) takes no edits
    - Today the edit keys still change a hidden line: notes on a hidden notes line, and R, E, Ctrl+X or Ctrl+V on a hidden cue line. The musician cannot see what changes.
    - To do: refuse every edit on a hidden line, with a message that says to press H to show it first. Selecting it with ↑ or ↓, H, Alt+Home and moving it with Alt+↑ or Alt+↓ still work.
    - EFS-1.5 (hiding a line) does not say this yet; carry it into the EFS when it is built.
    - Raised 23 Dec 2026.
- [ ] **Item 22** F3's other dialogs follow EFS-5.18 (only the item under the cursor is filled)
    - The tempo mark (B T), section tempo (T), dynamics (B Y) and meter (B M) dialogs always fill their first button (Accept), through `draw_hint_and_buttons` in `crates/render/src/screen_form.rs`. Their choice chips may keep the chosen choice filled too; not yet checked.
    - The Cue Apply Dialog already follows EFS-5.18 (`draw_button_row` in `screen_cue_dialog.rs`).
    - Raised 23 Dec 2026.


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
- [x] Step 14 — `Space`: F5 while playing: the playhead still jumps to the left edge before the last bar on screen.
- [x] Item 1 — Scrolling in F3 does not work as intended.
    - the top line (the lead line) should stay in place; then the next lines that fit all scroll one by one
        - cursor on lowest visible line; down pressed: that last line moves up replacing the line above and the next line that was not visible scrolls into view.
        - cursor on lowest visible line; up pressed: that lowest line moves up and is replaced by the line that was belelow it; just the opposite of down 
    - today bottom only is replaced; 
- [x] Item 2 — Editing Notes in F3
    - Pressing DEL on a line prompts to delete the line
    - Shift DEL is the convention used to delete entire objects throughout the program
    - A plain DEL should act as D (d) (found while editing notes; used DEL key to delete a note but was prompted instead)
    - >`17:09:15 UTC  Problem: A voice track keeps one line.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec19/VolcasDec19.song
    Screen: F3 Section Editor
    Section: "S5" (as it plays, entry 10 of 13), time through 1
    Bars selected: 2 to 2 of 4 as played
- [x] Item 4 — Use of X in an overflowed bar
    - after editing a bar via e the bar may be overfull, the red extra notes are shown. Pressing X should clear them.
    - today I have to wait till the bar is over by n .. message before pressing x
    - Change 1: pressing X while editing always drops extra notes, immediately cleaning up the offending bars. The X command is available and the overfull red notes display is continuous not just at bar entry (enter, moving out of the section)
    - Change 2: The full message needs to be changed to Bar is over full; X deletes extra notes.
    - >17:31:13 UTC  Problem: Bar 1 is over by 25/8 of a quarter note. X cuts the notes past its end, U undoes the changes to the bar, Esc keeps editing.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec19/VolcasDec19.song
    Screen: F3 Section Editor
    Section: "S3" (as it plays, entry 7 of 13), time through 1
    Bars selected: 2 to 2 of 2 as played
    Track: "VSample_Track1", elements 5 to 5 selected
    - The full details of the message are to be still available for ctl-? copying in case of error (Bar 1 is over by 25/8... ) for future debugging. The user should not see all this since this will be an common minute to minute occurence.
- [x] Item 5 — Unable to edit MIDI notes on the Rhythm line
    >17:41:42 UTC  Problem: "VSample_Track2" has no pitched notes to place a chord or a root on.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec19/VolcasDec19.song
    Screen: F3 Section Editor
    Section: "S6" (as it plays, entry 12 of 13), time through 1
    Bars selected: 1 to 1 of 1 as played
    Track: "VSample_Track2", elements 1 to 1 selected
    - Note that VSample_Track2 in section S3 allows pitched editting; section Transition Track 2 first bar, allows it.
    - The rule is that a Rhythm line should allow pitched editting (the notes on the staff represent their MIDI notes just like a pitched voice)
- [x] Item 3 — Hidden for room: list of tracks in F3
    - this text line shoud be replaced by a graphic symbol representing an up and down arrow (vertically inline with each other)
    - the up down mark on the right is partially overridden by the section canvas area; in S4 (a wide section) I can see the arrow is pretty close to showing exactly half of it (
- [x] Item 6 — In F3, Use of Home and End Keys
    - Today they navigate to the first and last note of the selected bar
    - Revised Spec: Home navigates to the Key Line, END navigates to the last line VSample_Track10 in our VolcasDec19.song test.
- [x] Item 7 — Revision to Scrolling and Display in F3
    - Observed: the Key line information is held at the top for the purpose of keeping the chords/harmony visible while the person composes on each line. However that information is already shown above the cues lines; the Chord Names and Chords in Roman Numerals are already shown.
    - Change so the lead line is no longer fixed while the other lines scroll; it is simply the first line and can be scrolled out of view just like any line.   
    - The lead line may be scrolled away; home returns to it; end scrolls so the last line in the section is the lowest line in the screen
- [x] Item 8 — Muting in F3
    - Observed: muting M on a line changes the repeat count in F1 to "left out", repeat count is zero.  This conflates muting and section play count #s (two concepts, one command)
    - Change: M now applies to lines in F3 only, it is a play back control not a compositional control (like changing repeats of section counts)
    - A muted line displays with a "muted" status; this is a workspace session status variable, not a data element in the .song file; each time the song opens nothing is muted
    - Pressing M toggles the mute status
    - The mute annotation will be under the line name in a easilly seen color, if not muted the annotation goes away (so there is no "unmuted" annotation)
    - Wanted later: M mutes or unmutes a track at once while the song plays. Needs the sender to drop or let through a track's events mid-play (and send note-offs for any note sounding when it is muted).
- [x] Item 10 — Edits heard while playing
    - Observed: notes and chords moved up or down while the song plays were heard only after Stop and Play.
    - Change: an edit that keeps the song's length, starting tempo and tempo changes is heard at once; the play goes on from where it is, each changed note from its next start. A note sounding when its pitch changes ends at once. Also live: library previews, key changes, undo and redo, note lengths inside a bar.
    - An edit that adds or removes bars or plays, or changes a tempo or ramp, is heard from the next Play; the message line says so.
    - Specified in EFS-5.17 and Musical Time and Clock, section 8.
- [x] **Item 11** Unable to add trp (q q q) function on both sets of 2 quarter notes in a 4/4 bar.  First trp can be added but not second. And triplets are shown with 3 above each note vs standard.
    >
    `
    04:43:12 UTC  Problem: Bar is over full; X deletes extra notes.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/Dec22Volcas/Dec22Volcas.song
    Screen: F3 Section Editor
    Section: "Intro" (as it plays, entry 1 of 4), time through 1
    Bars selected: 1 to 1 of 1 as played
    Track: "VSample_Track3", elements 1 to 3 selected
    Written as typed: B4:trp(q q q).
    Bar 1 is over by a quarter note. It is not in the song file until it fits: shorten or remove notes, or press X.

    and

    04:43:17 UTC  Problem: Notes past the bar's end cut: not done. a length of a triplet quarter note is no plain or dotted note value, so it cannot be written alone.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/Dec22Volcas/Dec22Volcas.song
    Screen: F3 Section Editor
    Section: "Intro" (as it plays, entry 1 of 4), time through 1
    Bars selected: 1 to 1 of 1 as played
    Track: "VSample_Track3", elements 1 to 3 selected
`
- [x] **Item 14** Cannot copy and paste a bar with | B4:trp(q q q) B4:trp(q q q)|
    - the line was a mono line
    >05:26:01 UTC  Problem: Not copied. a length of a triplet quarter note is no plain or dotted note value, so it cannot be written alone.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec22/VolcasDec22.song
    Screen: F3 Section Editor
    Section: "S1Arp" (as it plays, entry 3 of 3), time through 1
    Bars selected: 1 to 1 of 2 as played
    Track: "VSample_Track2", elements 1 to 6 selected
- [x] **Item 17** Cannot use the rhythm library with a midi line: After selecting a Rhythm Pattern:
    - >20:07:20 UTC  Problem: "VSample_Track1" has no pitched notes to place a chord or a root on.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec22/VolcasDec22.song
    Screen: F3 Section Editor, library pane
    Section: "S1" (as it plays, entry 2 of 3), time through 1
    Bars selected: 1 to 1 of 1 as played
    Track: "VSample_Track1", elements 1 to 1 selected
- [x] **Item 18** Cannot use the progressions library with a midi line: After selecting a progression:
    ->20:07:56 UTC  Problem: "VSample_Track1" has no pitched notes to place a chord or a root on.
    Song: /home/jim/Documents/Live_Lead_Sheet/songs/VolcasDec22/VolcasDec22.song
    Screen: F3 Section Editor, library pane
    Section: "S1" (as it plays, entry 2 of 3), time through 1
    Bars selected: 1 to 1 of 1 as played
    Track: "VSample_Track1", elements 1 to 1 selected
    - the blue outline must continue up and around the tab so that it clear what the selected tab is.

- [x] **Item 19** The blue outline of the selected tab in the right side Progressions and Rhythms tabs is broken.

