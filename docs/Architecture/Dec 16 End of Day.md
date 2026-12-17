# Dec 16 End of Day

Everything from today is built: all workspace tests pass, clippy is clean
and the release build is done. Nothing is committed yet; Jim commits and
pushes.

**Marked Done in the inventory (now Revision 15):**
- meter marks;
- B M meter change;
- meter patterns, in B M and in the section forms;
- time signatures drawn where the meter changes, smaller and thinner;
- the dynamics row placed below the lowest note and octave sign;
- F3 page turn while playing.

**Built, to try:**
- Basic cue editing on a cue line in F3. ↑ selects the cue line, R turns a
  bar's first rest into a cue and back, and E lets you type the bar.
- Before it can be tried in DemoDec16:
  - the Cues track must be un-commented;
  - the track must declare at least one cue in the song file, such as
    `cue "Start SQ-1"  destination "SQ-1"  start`;
  - the studio needs that destination, with a port and channel, under Cue
    destinations in F6.

**Fixed today after Jim's reports:**
- B M on a bar no longer removes the meter marks after that bar.
- The B commands (including B %) now work in a section whose bars change
  meter.

**Documents updated:**
- Song Notation, Revision 59;
- Data Model, Revision 11;
- EFS, Revision 40;
- Meter Change Heuristic, Revision 4;
- Editor Keys Cheat Sheet, Revision 50;
- README.

**Open or deferred:**
- **Q44 in Song Notation:** cue values that change, such as a CC ramp.
- **No F6 form for declaring cues:** proposed; waits on Jim's answer.
- **Cue editing not in the EFS or Song Notation yet:** waits until Jim has
  tried it.
- **Q7 in Editor Draft:** how the staff moves while playing. It does not
  mention the F3 page turn.
- **F2 and F4 while playing:** they still use the half shift, where the
  strip moves on by half its length when the playhead passes the middle.
- **Octave shifts on lead chords** (carried from Dec 14, now in the
  inventory as Not Done): some lead chords start too low, and the 8va sign
  adds only one octave. Today Alt+↑ or Alt+↓ writes a chord's octave shift
  in its brackets (vi[+P8]) and refuses a move of more than one octave from
  the clef's place. Ask Jim where it goes in the order, and check how
  standard notation and lead sheets place such chords before proposing
  anything.

To try it: `cargo run --release -p app`
