# song_play_test

Revision 10 — 12 Dec 2026 (the Demo studio's Beat track raises its maximum velocity to 127, which an accent of 127 now needs)

Revision 9 — 26 Nov 2026 (stop sends a Note Off for each note still sounding before Stop and All Notes Off)

Revision 8 — 25 Nov 2026 (plays through the sender crate, the same sending loop as the window; start from any bar, loop, stop, play again)

## What it proves

That a composed song, written in the notation of
`docs/Architecture/Song Notation.md` and sent where a studio configuration
says, sounds as written: `songs/Demo.song` through `songs/Demo.studio`.

The player turns the song into events (`player::song_plan`): the repeats
are written out in play order (the count-in bar, then two passes of the
two-bar verse), each voice's notes are placed with their gate lengths and
their velocities from the studio, and the cues go to their destinations.
The schedule adds Timing Clock, and Start at the first position and Stop at
the end on the studio's clock port.

What to hear in the Demo:

- **Count-in:** one bar of four beats on the `Beat` track (channel 15,
  note C4 = 60). The studio gives the Beat track `velocity mezzo_forte 80
  accent 127  maximum 127` (the maximum raised from its default 121 so the
  accent may send 127), so beat 1 (marked `>`) is velocity 127 and beats 2
  to 4 are 80. Checked on a MIDI monitor, 11 Nov 2026.
- **Beat** continues through the verses: beats 1 and 3 of the first bar
  are marked `>` (127), the other beats are 80. Validated on MIDI Monitor and by ear, Nov 2026.
- **Keys** (channel 1, normal 70): the harmony of the verses, written as
  roman numerals in C major (I, V, vi, IV, and in the later verses V, vi
  and vii°, ii), held for half notes (the IV for a whole note).
  Checked on MIDI Monitor and by ear, Nov 2026.
- **Bass** (channel 2, normal 100): the roots and passing notes written in
  the song, each one octave higher on the wire because the studio gives
  the bass `octave_offset 1 octaves`. `retrigger_gap 2 ms` applies.
- **Cues:** none in the current Demo (the `Cues` track and the SQ-1
  destination are commented out). Cues are marked as deferred in other documents.

## Tempo and meter changes between sections

A section whose tempo differs from the section before it gets a new anchor
at its first position (Musical Time and Clock, section 8): the player works
out that position's instant from the anchor before it, so the bars already
sent do not move. A meter change that keeps the beat's length (4/4 to 3/4)
changes nothing; one that changes it (3/4 to 6/8, the beat going from a
quarter to a dotted quarter) changes the speed in quarter notes per minute,
because the beats per minute carry on. The bar numbers the program prints
continue through the meter changes, each section counted in its own meter.
`songs/Nov15_features_1_7.song` has a section for each of the Nov 15
notations; its comments say what to listen for.

## Not applied yet (the program says so before playing)

- The legato mark has no effect yet.

## How to run

```
cargo run --release -p song_text --example song_play_test
cargo run --release -p song_text --example song_play_test -- path/to/other.song path/to/other.studio
```

Run from the project folder. The program opens one output port for each
port in the studio (`Clock`, `Harmony`, `Bass`, `Beat pulse`, `To SQ-1`
for the Demo), names them, and waits for you to connect them (the MIDI
router or `aconnect`). The client is named `Lead Sheet`.

The program plays through `crates/sender`, the sending loop the window
uses, so the window and this program send the same messages in the same
way. It takes one command per line, and the ports stay open between
plays, as in the window:

| Command | Does |
|---|---|
| Enter, or `play` | plays from the start |
| `from N` | plays from bar N (counted from 1 through the whole song) |
| `loop A B` | plays bars A to B again and again |
| `stop` | stops, silencing every note: a Note Off for each note still sounding, then Stop on the clock port, then All Notes Off on each track's channel |
| `quit`, or Ctrl+D | ends the program |

A new play while one is going stops it first, as in the window. After each
play the sender's timing report is printed (events handed over late, the
longest pause, the first notes).

To compare with the window: watch `aseqdump -p "Lead Sheet"`, then in
this program press Enter, `stop` during the count-in, Enter again, and
`from 5`; do the same in the window. The messages should have the same
structure.

As the song plays, one line is printed at the start of each play of a
section, so each repeat has its own: the section's name, its pass out of
its repeat count, its key, meter and tempo (in the meter's beats), and the
bar and beat where it starts, for example
`Section "A", pass 2 of 3: C major, 4/4, 100 beats/min (bar 5 beat 1)`.
A section played again by name (Song Notation, section 5) is announced
the same way. A count-in section says so and has no key. The lines for each note
that earlier revisions printed are gone; the sender does not report them.

## Findings

The unit and integration tests (`cargo test -p player -p song_text`)
check the notes, places and cues of the Demo against the score; the
sandbox has no ALSA sequencer, so the sending was not run where it was
written.

**5 Nov 2026, Bass only, to the Disting NT (raised two octaves on the
NT, so the Bass is audible).** The router's log of what `lead-sheet-bass`
sends matched the score exactly: C1 four times, a quarter rest, D1 as a
half note, G1, in the order note off then note on at each touching pair.
At the NT, a note that starts at the instant the previous note ends gets
no new gate (a pitch change, or silence for a repeated pitch); a note
after a rest gets its gate. Changing `retrigger_gap` from 2 ms to 350 ms
made no difference, as expected: the value is not applied (see above), so
that run says nothing about the gap.

`songs/Demo_bass.song`, with the same studio: the same Bass pitches as
eighth notes, each followed by an eighth rest, then four C notes the same
way. Every note had its gate and sounded as written. So the program, the
router and the NT's gate all work when notes are separated by a rest; what
fails is a note that touches the one before it. Not yet found: what the NT
receives at a touching pair (the order of the two messages, their timing),
and whether a gap of 2 ms is enough or a gap is needed at all.

Resolved by `alsa_output/examples/retrigger_gap_test`: the NT loses the
gate of a note that starts at the instant the previous one ends, and a
lead of 5 ms for the note off cures it. The program now sends the note off
of every touching note 5 ms early (more if the studio's `retrigger_gap` is
larger). To check: play `songs/Demo.song` about ten times and listen for a
Bass note without its gate. Not yet heard with this change.

## Revisions

- 5 Nov 2026, revision 1: first version.
- 5 Nov 2026, revision 2: findings of the Bass-only runs, including
  `songs/Demo_bass.song`.
- 5 Nov 2026, revision 3: the touching-note lead is applied; the Bass gate
  check is still to be heard.
- 7 Nov 2026, revision 4: "count" replaced by beat. The list "What to hear
  in the Demo" still describes the earlier Demo song, not the current one.
- 12 Nov 2026, revision 5: "What to hear" rewritten for the current Demo;
  count-in velocities are 127 and 80 (the studio's normal and accent).
- 15 Nov 2026, revision 6: a line is printed at the start of each play of
  a section.
- 25 Nov 2026, revision 8: plays through `crates/sender`; commands for
  play, `from N`, `loop A B` and `stop` on one set of open ports; the
  per-note lines are no longer printed. Not yet listened to.
