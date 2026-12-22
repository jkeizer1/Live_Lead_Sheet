# Live Lead Sheet — Cues, third design (concept)

Revision 6 — 22 Dec 2026 (Q5: Jim reverted to the studio holding the offset, set from F3; the documents to change are listed in Q5)

Revision 5 — 22 Dec 2026 (Q5 closed: the delay offset is written on the song's line, `cue_delay 5 ms`)

Revision 4 — 22 Dec 2026 (Q2 and Q4 closed; a delay offset in ms per cue line, Q5; hidden cue tracks take less space, Q6)

Revision 3 — 22 Dec 2026 (Q1 closed: `cue_line 2` numbers a cue control track's later lines)

Revision 2 — 22 Dec 2026 (left panel: changing a definition's default value leaves a use's own value as written)

Revision 1 — 22 Dec 2026 (first version: several lines per cue control track; cue lines rendered and composed as any line; the cue dialog with two independent panels; hiding and showing cue tracks)

This document holds the concept for the third design of cue composing. It
builds on `Cue_2.md`. Cue definitions, the messages, values at the use,
"1st repeat only", functions, and the studio's one port and channel per
cue control track stay as `Cue_2.md` states them. What changes is how many
lines a cue control track has in a section, how a cue line is rendered and
composed, and the cue dialog.

## Why

In `songs/VolcasDec22`, the Volca FM needs its Arp Type (cc 49) and its Arp
Division (cc 50) set on the same beat. Both go to the Volca FM's port and
channel, so both belong on the cue control track "VolcaFM_CC". A line holds
one cue at a time, and `Cue_2.md` (section 3) allows one cue line per cue
control track per section. The song therefore sends the two a quarter note
apart: `"ArpType" 40:q "AroDiv" 82:q`.

The cue dialog of `Cue_2.md` (section 10) sets where a cue starts with
beat buttons (1 2 3 4) and sixteenth buttons (– e + a), and its length with
note value buttons. Every other line in the program is composed with the
note keys on the line itself. The dialog breaks that convention.

## What changes from the second design

1. **A cue control track may have several lines in a section.** It starts
   with one; lines are added and removed.
2. **A cue line is rendered as any line:** rests, and cues as notes with
   their lengths.
3. **A cue line is composed with the note keys,** as any line. The cue
   dialog no longer sets where a cue starts or how long it is. E on a cue
   line opens the cue dialog, instead of typing the bar as text.
4. **The cue dialog has two independent panels.** The left panel defines
   cues. The right panel applies a cue to the selected element of the line.
5. **Cue tracks can be hidden and shown,** one or all.

## 1. A cue control track's lines

- In a section, a cue control track starts with one line. The musician
  adds lines to the track and removes them.
- Each line is a rhythm of its own: rests and cues, one at a time, filling
  each bar, as on any line (`Cue_2.md`, section 3).
- Every line of one track goes to the track's port and channel, set in the
  studio.
- Cues on different lines of one track that start at the same moment are
  sent at that moment, top line first, so the order of the lines sets the
  order of the messages.
- **Each cue line has a delay offset in ms.** Every cue on the line is
  sent that many ms after its instant. Some devices may need time between
  control changes; an offset on line 2 spaces its cue after the cue on
  line 1. Like `delay_trigger`, the offset is clock time in ms, not ticks,
  because a device's response time does not change with tempo. The offset
  is written on the section's line, after the line number:
  `line "VolcaFM_CC"  cue_line 2  cue_delay 5 ms  | … |`. A line with no
  offset is sent at its instants (0 ms). The studio holds no cue line
  offsets: it knows nothing of the song's sections and lines.
- Removing a line removes its cues.
- The song writes a line's number after the track's name: `cue_line 2`.
  A line with no number is line 1.

The Volca FM case:

```
line "VolcaFM_CC"              | "ArpType" 40:q r:q "ArpType" 0:q r:q |
line "VolcaFM_CC"  cue_line 2  | "AroDiv" 82:q r:h. |
```

On beat 1, the first line sends cc 49 value 40 and the second line sends
cc 50 value 82, both on the Volca FM's channel.

## 2. On screen

- Cue control tracks are rendered at the top, above all voice tracks, as
  today (`Cue_2.md`, Q6).
- Each cue control track shows its name, with its lines one under another.
- Each line is rendered as any line: rests, and cues as notes with their
  note values and dots. Each cue's label stands at its note: the
  definition's name, or the plain message, with the value written at the
  use (`ArpType 40`).
- **Hide and show.** A control hides the selected cue control track with
  all its lines, and shows it again. A second control hides every cue
  control track, and shows them again. Hiding changes the screen only: a
  hidden track's cues still play. The purpose of hiding is to free rows of
  the view for editing the other tracks. A hidden track still shows that
  it exists, in less space than its lines take (for example, one summary
  row); how it is rendered and how ↑ and ↓ move past it is Q6. The keys
  are Q3.

## 3. Composing a cue line

A cue line takes the same keys in the Section Editor (F3) as any line:

- ← and → move from element to element.
- R makes a rest a cue of the same length, and a cue a rest. The cue R
  places is the cue last placed on the line, or the first definition when
  the line has none.
- 1 2 4 8 6 3 set the length (whole note to thirty-second note), and `.`
  adds a dot.
- D or Delete deletes; Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste.
- **E or Enter on a cue opens the cue dialog** for that cue. The cue's
  place and length are the line's; the dialog does not set them.

## 4. The cue dialog

Two panels stand side by side. They do not interact: the left panel never
places a cue, and the right panel never changes a definition. A definition
made or changed on the left is in the right panel's list once it is
written.

```
┌ Cue on "VolcaFM_CC" line 2, bar 1, beat 1, quarter note ───────────────┐
│ Cue definitions           │ Apply to the selected cue                   │
│   LVL       cc 41 32      │   LVL       cc 41 32                        │
│   SPD       cc 43         │   SPD       cc 43                           │
│   Vel       cc 41 32      │   Vel       cc 41 32                        │
│   ArpType   cc 49 15      │   ArpType   cc 49 15                        │
│   AroDiv    cc 50 82      │ ▸ AroDiv    cc 50 82                        │
│                           │   start  stop  continue  program  cc        │
│ New   Edit   Delete       │                                             │
│                           │ Value     [ 82 ]                            │
│                           │ Passes    every pass   1st repeat only      │
│                           │ Writes    "AroDiv" 82:q                     │
│                           │                                             │
│                           │ [ Accept ]   [ Cancel ]                     │
└───────────────────────────┴─────────────────────────────────────────────┘
```

### Left panel: cue definitions

- Lists the song's `cue_definitions`.
- Menu options: **New**, **Edit**, **Delete**.
- New and Edit take the cue's name and its message, with the rules of
  `Cue_2.md`, section 1.
- A value in a definition is a default. Changing that value changes only
  the uses that write no value of their own. A use that writes its own
  value keeps that value, as an entry's setting overrides its section's.
- Delete of a cue that lines still place names every use; a second Delete
  removes the cue and every use (`Cue_2.md`, section 10).

### Right panel: apply a cue

- Lists the song's defined cues, then the plain messages (start, stop,
  continue, program, cc).
- The chosen cue's fields follow:
  - **Value**, when the message carries one. Required when the
    definition gives none (`Cue_2.md`, "Values at the use"). A function in
    place of the value, where `Cue_2.md` allows one ("Functions at the
    use").
  - **Passes**, only on a bar inside repeat signs: every pass, or
    1st repeat only (`Cue_2.md`, "First repeat only").
- **Writes** shows the element as the song will hold it.
- Accept writes the cue on the selected element. Cancel or Esc writes
  nothing.

## Open questions

**Q1 (CLOSED, Jim, 22 Dec 2026):** How does the song write a cue control track's second and later lines in a section?
- Conclusion: option (a). A line names its number after the track's name, `line "VolcaFM_CC"  cue_line 2  | … |`, as voice layers do. A line with no number is line 1.
- Context: `Song Notation.md` ("Voice layers") allows at most one line per track and layer in a section, and `Cue_2.md` (section 3) one cue line per cue control track per section. Several lines per cue track need a way to tell them apart in the song text.
- Options:
  - (a) A number after the track's name, as voice layers do: `line "VolcaFM_CC"  cue_line 2  | … |`. A line with no number is line 1.
  - (b) A name per line, declared in the track block as `voice_layer n "Name"` is.
  - (c) The track's name written again on a second `line`, the lines told apart by their order.
- Claude's recommendation: (a). It follows the voice layer pattern the notation already has. Not a conclusion until Jim confirms.
- Raised: Claude, writing this concept, 22 Dec 2026.

**Q2 (CLOSED, Jim, 22 Dec 2026):** Which cue does R place on a rest of a cue line, before the dialog chooses one?
- Conclusion: option (a). R places the cue last placed on the line, or the first definition when the line has none.
- Context: the song text cannot hold a cue without a name, so R must place some cue. Today R places the track's first cue (Editor Keys Cheat Sheet, F3, "Lines").
- Options:
  - (a) The cue last placed on this line; the first definition when the line has none.
  - (b) As today, the first definition.
- Claude's recommendation: (a), because consecutive cues on one line are most often the same cue with a new value.
- Raised: Claude, writing this concept, 22 Dec 2026.

**OPEN_QUESTION Q3 (raised 22 Dec 2026 17:06):** Which keys add a line to a cue control track, hide or show one cue control track, hide or show all, and move between the dialog's two panels?
- Context: the key that sets a cue line's delay offset (Q5) is to be chosen too. Today Ins inserts a cue line in the section, and Shift+Delete deletes the selected line, a cue line too. No key hides a track's lines. Every key chosen goes into the Editor Keys Cheat Sheet when built.
- Raised: Claude, writing this concept, 22 Dec 2026.

**Q4 (CLOSED, Jim, 22 Dec 2026):** In what order are cues sent that start at the same moment on different lines of one cue control track?
- Conclusion: top line first, so the musician sets the order by the order of the lines.
- Context: MIDI sends one message after another. For some devices the order matters: a Bank Select (cc 0 and cc 32) must come before the Program Change it applies to.
- Raised: Claude, writing this concept, 22 Dec 2026.

**Q5 (CLOSED, Jim, 22 Dec 2026):** Where is a cue line's delay offset written: in the song or in the studio?
- Conclusion: option (b), in the song, on each section's line, written `cue_delay 5 ms`. The studio must not know about the song's composition, and cue lines are edited too often for the studio to follow them line by line, even though the offset serves a device's timing.
- Context: Jim, 22 Dec 2026: each cue line has a delay offset in ms, because some devices may need time between control changes (not proven). `Song Notation.md` (studio, `delay_trigger`) already delays a voice track's events by n ms, as a device setting in the studio; it states that `delay_trigger` does not apply to cue tracks. Port, channel and the other device settings are in the studio, not the song (EFS-5.6).
- Options:
  - (a) In the studio, in the cue track's block, per line number: e.g. `cue_line 2  delay_trigger 5 ms`. Set once for the device; every section's line 2 takes it.
  - (b) In the song, on each section's line: e.g. `line "VolcaFM_CC"  cue_line 2  cue_delay 5 ms  | … |`. Each section may differ.
- Claude's recommendation was (a): the offset serves a device's timing, which is a studio matter.
- Raised: Claude, from Jim's delay offset, 22 Dec 2026.
- Pending revision (Jim, 22 Dec 2026, late): Jim reverted to option (a), the studio holds each cue line's offset, per line number, `cue_line 2  delay_trigger 5 ms`. The offset must be set from the Section Editor (F3): a key on a cue line asks for the offset in ms and writes it to the studio; Ctrl+S saves the studio with the song. Going to the studio pane (F6) for each change is not acceptable, because composing cue lines is highly iterative. Consequence: line 2 of a track has one offset in every section. The conclusion above is not yet rewritten. Documents to change, one at a time:
  - `Cue_3.md`: this Conclusion line; section 1, the delay bullet (offset in the studio, not on the song's line); section 3, a bullet for the F3 key; section 2, possibly the offset shown beside the line's number (Claude's proposal, not yet confirmed).
  - `Song Notation.md`: the studio's `delay_trigger` also applies per cue line (today it states it does not apply to cue tracks).
  - `Experience Functional Specification.md`, EFS-6.6: the studio's device timing includes a cue line's offset.
  - `Editor Keys Cheat Sheet.md`: the F3 key, once Q3 chooses it.
  - Code, when built: `crates/player/src/song_plan.rs` refuses `delay_trigger` on a track that is not a voice track.

**OPEN_QUESTION Q6 (raised 22 Dec 2026 17:16):** How is a hidden cue control track rendered, and how do ↑ and ↓ move past it?
- Context: the purpose of hiding is to free rows of the view for editing the other tracks (Jim, 22 Dec 2026). A hidden track must still show that it exists, but cannot take the space its lines take today. EFS-1.12 never hides a track silently.
- Options for rendering:
  - (a) One summary row for every hidden cue track together, listing their names.
  - (b) One summary row per hidden cue track.
- Options for ↑ and ↓:
  - (a) ↑ and ↓ stop on the summary row and never on a hidden line; a key on the summary row shows the tracks again.
  - (b) ↑ and ↓ pass over the summary row; only the show key reaches hidden tracks.
- Raised: Jim, on the hide control, 22 Dec 2026.
