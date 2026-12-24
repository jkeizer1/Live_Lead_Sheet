# song_notation_test

Revision 11 — 23 Dec 2026 (cue lines of voice tracks; no cue destinations)

## What it proves

That a song and a studio configuration written in the notation of
`docs/Architecture/Song Notation.md` (sections 4 to 6) load, and say what
was meant:

- `songs/Demo.song` loads and is printed track by track, section by
  section and bar by bar in the musician's terms ("bar 2 beat 2: a half
  note — chord ii7"). Reading the printout against the file shows that
  every element plays what it writes for the length it writes, that `/`
  plays the chord before it again, that the key and meter are right, and
  that a section's tracks with no line rest. A track with several voice layers
  in a section is printed layer by layer, each headed by its number, or
  its name when the track gives it one.
- `songs/Demo.studio` loads, and the studio covers the song: every track
  has its port and channel, and every accent mark the song uses has a
  velocity. A voice track's cue lines go to the track's own port and
  channel, so they need nothing more; each cue line is printed headed by
  its number ("Keys, cue line 2:").
- Eight kinds of mistake each produce the one message EFS-6.3 asks for (the
  file, the line, what is wrong and what to type instead): a line for a
  track the song lacks, a chord on the mono bass, a first note with no
  length, a line in the old order (length first), no
  clock and transport track, a chord the notation does not know, a studio
  block with no port, and a duration without its unit. A file with a mistake loads nothing.
- A song track with no entry in the studio, and an accent mark the studio
  gives no velocity for, are caught by the coverage check; those two are in
  the unit tests of `studio_file.rs`.

The Demo's `Beat` track is an ordinary `mono_voice` with `notes midi_note`,
which writes note names with the accent where it is wanted
(`| C4:q> C4:q C4:q C4:q |`) and is never transposed; there is no beat pulse
track type, and the studio gives it a port, a channel and velocities like any
voice. The pitched tracks write named notes (`| C2:h G2:h |`) and chord numerals,
which their clef places, and the program prints each track's notes.

It sends no MIDI. Playing the song is `song_play_test`, the next step.

## How to run

```
cargo run -p song_text --example song_notation_test
cargo run -p song_text --example song_notation_test -- path/to/other.song path/to/other.studio
```

Run it from the project folder. The exit status is 0 when both files load,
the studio covers the song and every built-in mistake gives its message.

## Findings

Not yet read by Jim.

Written while building it: a mistake in a track block or a section is
reported once, at the line of the mistake, and the block is then not checked
again, so one typo does not give a second message about the same block.
Chord names are shown as Roman numerals; the chord's notes (D minor
seventh, and where it sits on the staff) are worked out in `song_play_test`.

## Revisions

- 5 Nov 2026, revision 1: first version.
- Revision 2, 5 Nov 2026: the beat pulse is a mono voice; Demo files changed.
- Revision 3, 7 Nov 2026: places named in beats (and pulses in compound meters); tempo written in beats/min.
- Revision 4, 8 Nov 2026: song lines write what an element plays first, then its length (Song Notation Revision 15); voice layers printed; the mistake "a first note that says nothing" became "a first note with no length", and "a line in the old order" was added.
- Revision 6, 19 Nov 2026: the "chords with no key" case is gone: every song now starts in a key (the song_composition names it), so a section always has one. The songs now end with a song_composition.
- Revision 5, 14 Nov 2026: the nine bad songs and studios are files in `songs_canonical/song_notation_test/`, each with a comment saying what is wrong, instead of text inside the program; the lines in the expected messages moved down by the two comment lines.
- Revision 8, 4 Dec 2026: Song Notation Revision 33 removed the short forms. The canonical bad songs write every other element in full, so each still gives its one message; "a first note with no length" now reads `"I" has no length. Write it after a colon, e.g. I:q`.
- Revision 7, 27 Nov 2026: tracks declare `notes pitched` or `notes midi_note` and the program prints it; the canonical songs write pitched lines as intervals (Song Notation Revision 29), so the expected line numbers moved down by the inserted `notes` lines.
- Revision 9, 5 Dec 2026: Song Notation Revision 34 names the notes. The canonical songs write named notes in place of intervals and no `tonic_octave`; every section but the count-in writes a key. The expected messages are unchanged.
- Revision 10, 7 Dec 2026: every song declares `chord_numeral_standard` (Song Notation Revision 37). The canonical songs write `chord_numeral_standard key_dependent` on the line after `song`, so the expected line numbers below it moved down by one.
- Revision 11, 23 Dec 2026: cues are placed on a voice track's cue lines (`Cue_Spec.md`); the program prints each cue line by its number, and the coverage check no longer speaks of cue destinations.
