# Dec 12 start of day — responses to the six Dec 9 items

Revision 3 — 12 Dec 2026 (Q4 closed; no questions remain open)

Revision 2 — 12 Dec 2026 (Q1, Q2 and Q3 closed; items 2, 3 and 4 restated)

Revision 1 — 12 Dec 2026

My responses to Jim's Dec 12 comments on the six items in `Dec9_EOD.md`
that were listed as conflicts and decisions waiting for Jim. Each item
states the issue and its implications. Choices still needed are in "Open
questions" at the end.

## 1. Softer (`<`) and still softer (`<<`) on a single note

**What I got wrong.** The requirement that marks are drawn as in standard
notation, on the element that carries them, in the rhythm line and on the
pitch staff (EFS-1.5c) names five marks as examples. I read it as the
complete list; the complete list is the marks table in Song Notation.
LilyPond had no place in the finding: it is an experiment, not a feature,
and never limits this program. The dynamics line is a separate matter;
marks on single notes stay in the note line. There was no conflict and no
reason for the complication.

**Issue.** Song Notation's paragraph on marks (section 3) still says `<`
and `<<` have no sign on the staff, and the staff column of its marks
table says "nothing" for both. That text predates Jim's 9 Dec rule that
every composed mark is rendered.

**Implications.** That paragraph and the two table rows in Song Notation
change. The specification needs no change. In code, F3 draws nothing for
`<` and `<<` today; the coding sprint draws them at the note, as for accent
and marcato, with the signs Q1 settles.

## 2. Same-again (`/`) in F3

**Issue.** None; withdrawn. When a song is read, the song reader
(`crates/song_text/src/song_line.rs`) gives each `/` the chord before it in
the line, looking back to the left. Everything after the reader, F3
included, receives that chord, and F3 renders the chord again, which is
correct. When the editor writes a line back to the song file, a chord equal
to the one before it is written as `/` (`crates/composer/src/line_text.rs`).

**Implications.** None.

## 3. Octave signs that change nothing

**Issue.** A rendering gap, not a question. A `loco` composed where no
octave sign is in force, or a `+8va` composed where `+8va` is already in
force, draws nothing in F3 today, so a composed element is invisible on the
staff.

**Implications.** F3 draws every octave sign where it is composed: `loco`
as the word, `+8va` and `-8va` as a fresh 8va or 8vb label with its line.
A coding sprint item, last in the order.

## 4. Tempo marks

**Jim's answer:** standard engraving, a metronome mark (the beat's note =
the number), at the start and wherever the tempo changes. Accepted.

**Implications.** The note in the mark is the beat's note as the meter
defines it (a dotted quarter in 6/8), since tempo already counts beats. A
tempo ramp is drawn as engraving draws one: `accel.` or `rit.` with a
dashed line to the mark of the tempo it reaches. Keys to add and change
tempo marks are proposed with the code and go into the Editor Keys Cheat
Sheet in the same step.

**Documents.** One file changes: `docs/Architecture/Song Notation.md`,
section 5, "Tempo marks on the lead line" and "Tempo ramp", which say how
tempo marks are composed but not how they are drawn. The specification
needs no change: the section editor's staff requirement (EFS-5.12) already
says F3 renders what is composed.

## 5. Repeat signs in F3

**Issue.** There is no conflict between requirements; there are two views
with different rules:

- the play strip writes repeats out in play order, without repeat signs
  (EFS-1.6);
- the section editor (F3) renders a repeated passage once, with its repeat
  signs, and while playing shows which pass is playing, such as `2 of 4`
  (EFS-5.12).

F3 today reuses the play strip's drawing, so it writes repeats out. That
is the gap.

**What "written bars" meant.** The bars as they stand in the song file
between `|%` and `%|`, which after the fix is also what F3 renders. "Played
bars" are the bars in play order, each repeated bar counted again on every
pass.

**Implications.** Once F3 renders the passage once, moving the selection
from bar to bar, and paging, step through the bars F3 renders; otherwise an
arrow press would step into a second pass that is no longer drawn. The
play count written after the opening sign (`|%3` plays three times) must
also appear on the staff (Q4).

## 6. Rows for the dynamics line and for cues

**What I got wrong.** Their place is already stated in Song Notation
(section 5): the dynamics line is drawn above the staff, or its highest
ledger line, and below the chord symbols; a cue sent to a voice track is
drawn above that track's staff. Nothing needs deciding now.

**What remains.** Keys to select and edit these rows do not exist yet. They
come with implementing the rows and go into the Editor Keys Cheat Sheet
then. Withdrawn as a decision.

## Open questions

**Q1 (CLOSED, Jim, 12 Dec 2026) — the sign for softer and still softer.**
Conclusion: `<` and `<<` are drawn as the signs `<` and `<<` at the note,
in the rhythm line and on the pitch staff, as accent and marcato are.

Raised 12 Dec 2026, start of day, by item 1 above. Standard notation has no
articulation sign for a single softer note. Options: (a) the accent sign
reversed for `<`, and two reversed accent signs for `<<`, so the staff
mirrors what is composed; (b) SMuFL's unstress sign for `<`, with a second
sign still to be found for `<<`. Recommended: (a).
DEC 12: DECISION - use < and << (already advised)

**Q2 (CLOSED, Jim, 12 Dec 2026) — how F3 renders `/`.** Conclusion: no
question. `/` is the chord before it, found by looking back to the left
when the song is read; F3 renders that chord. See item 2.

Raised 12 Dec 2026, start of day, by item 2 above. Options were: (a) draw
the voicing again with no chord symbol above it; (b) a slash notehead on
the pitch staff in place of the voicing. Both rested on the wrong premise
that F3 should show `/` differently from the chord it repeats.

**Q3 (CLOSED, Jim, 12 Dec 2026) — octave signs that change nothing.**
Conclusion: no question; a rendering gap to fix. F3 draws every octave sign
where it is composed. See item 3.

Raised 12 Dec 2026, start of day, by item 3 above. Options were: (a) draw
each where it is composed; (b) the editor never composes one and the loader
refuses a song that has one.

**Q4 (CLOSED, Jim, 12 Dec 2026) — the play count on F3's staff.**
Conclusion: standard convention. Nothing for a repeat played twice; `×3`,
`×4` and so on above the closing repeat sign. No document changes: F3's
staff already renders repeat signs as standard notation does.
Changed later on 12 Dec (Jim, after trying it): every repeat has a bracket
over it, from its opening to its closing sign, with its plays at the right
end, `×2` included, in a brighter colour than the staff, so the start of a
repeat can be seen when % or { } is pressed.

Raised 12 Dec 2026, start of day, by item 5 above. Standard engraving marks nothing for a
repeat played twice and writes the count above the closing sign otherwise.
Proposed: nothing for twice; `×3`, `×4` and so on above the closing
repeat sign.
