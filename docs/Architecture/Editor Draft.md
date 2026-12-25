# Live Lead Sheet — Editor, first draft
Revision 30 — 25 Dec 2026 (the key a fifth is G, as F turns Follow on or off)

Revision 29 — 25 Dec 2026 (F2: Ctrl+R restores the song as it was when F2 was opened)

Revision 28 — 25 Dec 2026 (F2: the section as a block of lines and bars; a new Section Key moves its notes the way that keeps them on their staves)

Revision 27 — 20 Dec 2026 (the sender takes muted tracks and edited events while playing)

Revision 26 — 20 Dec 2026 (F3: Shift+Delete removes a line, cue lines included)

Revision 25 — 17 Dec 2026 (Q7 closed: the page turn while playing)

Revision 24 — 17 Dec 2026 (F3: Changed S key; E now edits the Section (was enter); and ESC or enter or ESC returns; unclear if there is content below in Claude's verbosity

Revision 23 — 16 Dec 2026 (F3: Ins and Delete for cue lines; B M for meter changes, as meter marks on the lead line)

Revision 22 — 14 Dec 2026 (F3: the dynamics line drawn, B Y)

Revision 21 — 14 Dec 2026 (F3: the key and tempo in the left column, an entry played several times drawn once, tempo marks over the first note, B T, T and K dialogs)

Revision 20 — 14 Dec 2026 (tempos are written in beats/min only)

Revision 19 — 13 Dec 2026 (built: B R, B %, B I with its question at a repeat's edge, B I Home / End, B D, B `"`, `"` ← / →, D, U, F1's `"`; still to build: B / and the one-bar repeat sign, Ins / Delete for lines)

Revision 18 — 13 Dec 2026 (keys in line with Editor Keys Cheat Sheet Revision 34, not yet built; the one-bar repeat sign `| % |`)

Revision 17 — 12 Dec 2026 (open question: the grand staff's bass staff cannot be edited on its own)

Revision 16 — 12 Dec 2026 (lines whose repeat signs differ: rendered in red in F3, settled with Esc)

Revision 15 — 12 Dec 2026 (studio pane: each track's velocities, minimum to maximum, with softer and still softer)

Revision 14 — 12 Dec 2026 (B Alt+Ins: a bar inside a repeat, before its first bar)

Revision 13 — 12 Dec 2026 (a new sample source bar holds the clef's default note, now built)

Revision 12 — 12 Dec 2026 (bars: every line together, new bars, and repeat signs as bars are inserted, duplicated and deleted)

Revision 11 — 7 Dec 2026 (an entry's modifiers; the section as composed or an entry as it plays; keys of either mode, no copy)

A first working editor and player screen, built as a fast sprint to be tried,
not a specification. It is the basis for writing the authoring view's
requirements properly (EFS section 5). What it does is listed in `README.md`
("The program"); this note says why it is shaped as it is, what it leaves out,
and the questions it raised.

## The idea in one paragraph

The song text stays the one source of truth. Every edit the screen makes —
applying a progression or a rhythm, moving a chord by a degree, transposing a
section, changing a repeat — writes new song text, which the song file's own
reader reads back before it is taken. A text that would not load is refused,
with the reader's message, and nothing changes. So the file the editor saves
is always one that plays (EFS-6.2, EFS-6.3), it stays readable and editable
by hand in any editor, and undo is a list of earlier texts.

## Composing at the level the musician is thinking

The musician works on one level of the song at a time. Five **modes**, in
the order of the song's hierarchy, each render their own view, open their
own library tab and say where an edit goes. Each button names what it is for
and carries its key; the header always says what an edit changes now
("Editing: Bass line (coupled), "Verse" bar 2, note 3").

| Key | Mode | Works on | View | Library |
|---|---|---|---|---|
| F1 | Arrange Song Sections | the song_composition block, and nothing else edits it: the song's starting key, meter and tempo, key and tempo change lines, the entries (section, plays, the entry's own key and tempo); new sections are made and named here, not composed, and a section's own settings are changed (S) or the section deleted (Shift+Delete) | one row per line of the block; each entry's bars and harmony to the right, in green, as derived values | Progressions |
| F2 | Compose Sections | one section as a block of lines and bars: its key, and the notes and chords of a selected block moved by interval | the section's lines as lanes, the selected block shaded | none |
| F3 | Section Editor | the music on a section's lines, note by note, and its bars | the staff | Rhythms |
| F4 | Song Harmony | the lead line's chords | every entry's bars with chord symbols and numerals | Progressions |
| F5 | Track Harmony | one track's own harmony: a sampled line's source, or a chord track's chords | the staff, the selected bars shaded | Progressions |

A section is made and named in F1, with a line for every voice track, each
one bar of rest. F1's section
settings form (S) changes an existing section's name, meter, own key, own
tempo and count-in; each value that changed is written where it stands, and
the meter changes only while the section holds nothing but rests. Shift+Delete
deletes a section and every entry that plays it, asking first. Its bars
belong to the Section Editor (F3) ("Bars", below). Its lines other than
each voice track's own (voice layers above 1, dynamics and cue lines), and
its meter changes, belong to F3 too: B Y makes and changes a dynamics line;
Ins adds a cue line and Shift+Delete removes the selected line, as it
deletes any object; B M changes the meter from a bar,
as a meter mark on the lead line; voice layers wait on their design.

**Every voice track has a line in every section.** The musician sees what
every track does in every section, silence included, as in a band score,
and never adds a voice track's line by hand. A new section gets a line for
each voice track, and a track added in the settings gets one in every
section. When the editor reads a song in which a section lacks a voice
track's line (a song opened, or reloaded after an edit by hand), it adds
the line without asking. An added line is rests throughout the section,
and reaches the file with the next Ctrl+S. So an edit always works on a line
that is in the song text.

**Coupled and sampled are the composed line's form, not a mode.** A coupled
line has each note or chord with its own length; a sampled line has a sample
source and a rhythm line that takes from it (Song Notation, "Sample sources
and uncoupled lines"). The composed form is the musician's deliberate choice,
so the screen renders each line in its own form and labels it, leaving no
doubt what is composed:

- a coupled line is one staff, the notes with their values;
- a sampled line is three rows: its sample source as composed, labelled with
  where the source comes from and its play mode (*own, static* for every
  song today); its rhythm line; and a staff of the notes the rhythm takes
  from the source, in a quieter colour and labelled *notes from source +
  rhythm*. Once a source marches, those notes are only where it starts (see
  Q9 and Q10).

**The section as composed, and the entry's modifiers.** A section is
composed once. A song composition entry passes parameters to the player and
to the editor's views: its modifiers. Today there are two, the key the entry
plays the section in (a transposition from the section's own key) and the
tempo it plays at when not the section's own. Later modifiers are of the
same kind, such as a sampled line's behaviour (track and hold, a source
moving by scale steps over time), and some of them are known only as the
entry plays. So the editors edit the section as composed, and show an entry
as it plays.

**The section's key and tempo in F3.** The staves carry the key signature,
which is where the musician reads the key. The left column, beside the rows
above the staves, states the rest in small, plain text, centred up and down
in that space and left justified: `Section Key: C major`,
`Section Tempo: 140` (or `none`), and for the entry shown,
`Entry Tempo: 145` and `Entry Key: C major`; tempos there are plain numbers
of beats/min. The section's name on the staff stands alone, without its
key, over the first note of its first bar, in line with the tempo marks and
chord symbols. K opens F1's key grid for the section's own key (a key
chosen moves its notes and chord numerals), T the section tempo dialog, and
S Enter the section settings form (name, meter, key, tempo, count-in), as
in F1. F2, F3 and F4 show either the section as composed or one entry as it
plays, as F1's cursor says: a row of F1's sections list shows that section
as composed, in its own key; an entry row shows that entry, in its key and
tempo. A click on `Section Key:` shows the section as composed, and
`(as composed)` stands under it. Below stands one line for each other key
the composition's entries play the section in (`Transposition: E minor`); a
click on one shows the first entry that plays the section in that key. An
entry that plays its section several times is drawn once, `×3` after the
section's name; while it plays, the playhead goes through the same bars
each time and the mark reads `2 of 3`.

**Tempo marks in F3.** A tempo mark stands on a row of its own under the
section names and repeat brackets, over the first note of its bar, in the
soft colour of `accel.` and `rit.`, so it does not compete with the chord
symbols. B T opens the tempo mark dialog for the selected bar; on a bar
inside a ramp it edits that ramp. A ramp that ends with the section's last
bar shows the tempo it reaches just before the final barline.

**Dynamics in F3.** A track's dynamics line is drawn below its staff, and
between the two staves of a grand staff (EFS-5.12), in the soft colour:
each level as its italic letters (SMuFL `dynamicPP` to `dynamicFF`) over
its place in the bar, each crescendo and diminuendo as one hairpin from
where it is written to the next level, across the bars between, as it
plays; past the view it runs to the section's last bar in view, and one
begun before the view comes in from the left, already part open. A track
gets the row only when it has a dynamics line in view. B Y opens the
dynamics dialog for the selected bar of the selected track: a level at
the bar's start, holding or a crescendo or diminuendo, a level at the end,
and the bars it covers, picked with ← → or a click. It writes `mf:w`,
`p < f`, `< f` and the like between the bar's barlines; over several bars,
`p <` in the first, stretches after, and the end level on the last bar's
last beat (`r:h r:q f:q`), which it shows again so when reopened;
Remove writes a stretch with no change (`r`). A track with no dynamics
line gets one with the bars and repeat signs of its first line. A bar the
choices cannot show (a level in the middle of the bar) opens with its text
shown, and Accept replaces it. An edit is always written into the section as
composed, and is heard in every entry that plays it. In an entry's view the
edit is taken back through the entry's modifiers, and refused where a
modifier cannot take it back exactly: today, a key of the other mode (in a
C minor view of a C major section, B and B♭ both show as B♭). The refusal
says to edit the section as composed instead, from `Section Key:` or F1's
sections list. The count-in shows the key the song starts in.

An applied rhythm or progression goes where the line's form says: a rhythm
plays a coupled line's own notes or chords, or goes to a sampled line's
rhythm line; a progression goes onto a coupled line or into a sampled line's
source. Only a track whose line holds nothing but rests takes the lead's
harmony. The form is
changed on purpose only, with C (F3) or a click on the track's form label,
asking first. Coupled to sampled keeps every note: each bar's source is shared into
as many even parts as it takes for every note to start on a part of its own.
Sampled to coupled composes the derived notes into the line; a source that
changes while a note sounds (track and hold) cannot be coupled, and the line
stays sampled.

**Player views (to come).** What a player sees is the player's choice, not
the composed form: a lead-sheet view (the play strip of EFS-1.5: the lead's
chord symbols, a rhythm line, the voicings at their changes) for playing an
instrument from the chords, and a voice view (the focused track in its
composed form, the lead's chords above) for playing or recording one part,
for example CV and MIDI to a modular synthesizer while the bass is focused.

The staff of F3 and F5 renders the section's lines as composed (EFS-5.12):
a repeated passage once, with its repeat signs, and each function as its
text on the staff. The musician zooms it (EFS-5.13). The form strip across
the top, with repeats written out so each entry is as wide as it plays, is
always shown: every
entry as wide as it lasts, on a lane coloured by its key, with the playhead
(EFS-1.2).

**Bars.** A section's bars are the same in every line, so the bar keys
(EFS-5.15) change every line of the section together; to
change one line's bars only, copy and paste. B / is the exception:
- in this line only, the selected bars play the bar before them again;
- each is drawn as the one-bar repeat sign (`| % |` in the song text).

Every line must have the same
repeat signs; where they differ, the bar keys refuse and name the two lines.
F3 then renders each line's own repeat signs in red, and refuses edits of
the section's notes and bars, and Play, until Esc replaces the signs with the
bars written out (EFS-5.12).
A new bar is rests. A sample source line cannot hold rests, so there a new
bar is the clef's default note: the section's tonic placed by the clef (Song
Notation, section 4) on a pitched track, the note on the clef's middle line
on a MIDI note track (B4 treble, D3 bass); another source bar is copied in to
change it. In a repeat, the repeat signs are written in the text of the
repeat's first and last bars, so they move when those bars change. A bar
duplicated after the repeat's last bar takes the closing sign. A bar inserted
at the repeat's first bar (B I ←) or last bar (B I →) asks where it goes:
- % puts it inside the repeat, and the opening or closing sign moves to it;
- Enter puts it outside, before the opening sign or after the closing sign.

B I Home and B I End insert a plain bar at the section's start or end,
outside any repeat. When the repeat's first or last bar is deleted, its sign moves to
the bar now at that end; when its only bar is deleted, the signs are deleted
with it.

**Browsing is free.** Moving through a library shows the row applied to the
selected bars at once, rendered as the song would be, marked PREVIEW. Nothing
is composed into the song until Enter applies it; Esc drops it. Space plays
the preview, so a progression or a groove can be heard in place before it is
applied.

**Moves by interval.** One set of keys moves whatever is selected, in every
mode: Shift+arrow a semitone, Ctrl+arrow a scale step, Alt+arrow an octave. A
scale step moves a note to the key's next note and a chord to the next degree's
own chord (`I` to `ii`, `IM7` to `ii7`), so the composer thinks in degrees and
the letters follow. On a chord, Alt+arrow writes the chord's octave shift
(`vi[+P8]`), so the staff shows the chord moved. A scale step on a section
drawn in a transposition moves in that key's scale, and is written back in
the section's own key. Changing a section's own key (K and G in F2, the key
dialog, or the section settings form) transposes the notes of its pitched
lines with it, up or down, whichever leaves them nearer the middles of their
staves, and its chord numerals follow the key. Notes of a `notes midi_note`
track never move with a key; they are moved only by the semitone and octave
keys.

**F2, the section as a block.** F2 shows the section's lines as lanes
across its bars. The musician selects a block of them and changes its
harmony there. The selection is one bar of one line, widened over bars and
over lines. It can also be a whole row (one line across every bar) or a
whole column (the selected bars on every line). The interval keys move the
notes and chords in the block, and nothing outside it. A sampled line's move
goes to its source. K and G move the key the selected entry plays. In
Section Only they move the section's own key. Each opening of F2 keeps the
song as it is then, and Ctrl+R brings it back, so the musician can try
changes freely and still return. F2 changes nothing else: an
entry's plays and tempo belong to F1; a line's form, the section's tempo and
the library's rhythms belong to F3; progressions belong to F4 and F5; new
and deleted sections belong to F1.

**A key override in F1.** A song composition entry's key override may be
major or minor, whatever the section's own mode, and so may a Section Key
changed in the key dialog (K) or the section settings form (S). No copy of
the section is made. An entry's key plays the one section in that key; a
new Section Key rewrites the section's notes and chord numerals in the
file. The section moves first to the new tonic: for an entry's key, the
nearest way; for a new Section Key, the way that leaves its notes nearer
the middles of their staves. It then moves between major and minor at that
tonic: each note goes to its scale
step in the new scale, and each chord of the old scale becomes the new
scale's chord on the same degree. The rules, with the notes and chords that
keep their pitch or kind, are in Song Notation, section 5. MIDI note tracks
do not move.

An entry's key dialog (K) offers four choices. *Entry Key* writes the
entry's Section Key Override. *Section Key* writes `use_section_key_default`
on the entry, so the entry plays its Section Key whatever Song Composition
Key stands above it. *Current Song Key* writes nothing on the entry, which
then follows the Song Composition Key of the key line above it, or its
Section Key when there is none (Song Notation, section 5). *Song Key from
here* writes the key line just above the entry, or adds one, and takes the
entry's own key off, so the song is in that key from this entry on; the
first entry has no such choice, since the starting key transposes no
entry. The tempo dialog (T) offers the same four: *Entry Tempo*, *Section
Tempo* (`use_section_tempo_default`), *Current Song Tempo*, and *Song Tempo
from here*, which on the first entry changes the song's starting tempo.
Delete on the key or tempo cell takes the entry's own value or its use of
the section's off, as *Current Song Key* or *Current Song Tempo* does. Each entry's key and tempo
carry a faint word for where they come from: `entry`, `section`,
`current_song_key` or `current_song_tempo`.

**Apply** (Song Notation, section 7) is built as specified, rules 1 to 4: the
rhythm and the harmony can each come from the library or from what the line
already holds, so either can be swapped while the other stays. A bass line
takes the roots of the lead's chords only when asked (B R, in F3), or when its line
holds nothing but rests.

**Song and studio settings (F6).** One dialog in two panes. The song pane
edits the title, the chord numeral standard, and each track's name, type,
notes (`pitched` or `midi_note`), clef, lead, voice layer names and order;
tracks are added and deleted here. A track the song uses (a line of it holds
notes, chords or cues, or a cue sends to it) keeps its type and notes and
cannot be deleted; the dialog says to remove the song's use of it first. A
track whose lines hold nothing but rests is not in use: it may be deleted or
change its type or notes. Deleting it, or changing it to a type that is not
a voice, removes its lines of rests. The studio pane edits the studio
file: its name, its ports, each track's output (port, channel, its velocities
from softest to loudest — minimum, still softer, softer, normal
(`mezzo_forte`), accent, marcato, maximum, the four marks optional — octave
offset, retrigger gap, delay trigger) and
the cue destinations. A red mark beside a track says what the studio lacks
for it. Both files are written by Ctrl+S.

**Files.** File, New song makes a song in a folder of its own, with a studio
and a MIDI router configuration beside it; Copy song copies a song folder
under a new name; Open song uses a folder browser drawn by the program. A song
or studio with mistakes opens the **Repair** view: each mistake with its file,
line and text, which can be edited, inserted after or tossed (a tossed line is
noted at the top of its file), with playing and editing off until the list is
empty.

## Where the code is

- `crates/composer` (new): song authoring, with no window, file or MIDI. The
  document (text, song, undo), the outline of where entries, sections and
  lines are in the text, the edits, apply, interval moves, chord symbols, the
  libraries as browsed, the timeline the screen draws, and the session that
  takes commands. Apply's place was left open by Song Notation, section 8.
- `crates/render`: the editor's screen (`screen*.rs`), laid out from the
  session, with click regions; the spike's strip stays for `layout_preview`.
- `crates/app`: the window, the key map, and the song file (saved, watched).
- `crates/sender`: the sending loop and its thread, which play a schedule to
  a MIDI output from any place in the song, once or looping, and stop on
  command; while playing it takes muted tracks and edited events without
  stopping (Musical Time and Clock, section 8). The window controls it and
  reads where the song is. The output
  is behind an interface, so the loop is tested against a recording output
  with a simulated clock. It reports, after each play, how many events it
  handed over late and its longest pause between looks at the clock.

## Left out of this draft

Beams (flags are drawn), slurs and proper ties, collision handling in chords,
cautionary key signatures, the tempo slider, the cues panel, the warnings
region, the text pane (the song file can be edited in any editor and is
reloaded), MusicXML, and the second advance method (the strip uses the half
shift). The window's hide/show staff control of the spike is not carried over.

Attributes of the Data Model that the editor cannot yet change (each is
written by hand in the song file):

- A track's cue definitions (name, destination, message), and a track's
  notes once its lines hold notes or chords.
- Voice layers above 1; beat grouping. (Cue lines: Ins and Shift+Delete in F3;
  dynamics: B Y; the meter of bars that hold music: B M, Meter Change
  Heuristic.)
- An entry's section, changed in place (remove the entry and add another).

## Open questions

Every open question of this draft is here, labelled OPEN_QUESTION with its
number and the date and time it was raised. Each block gives the question,
its context, what was found, the options (a recommendation is not used until
Jim confirms it), and where and when it was raised.

**Q1 (CLOSED, Jim, 27 Nov 2026):** Should an entry's own key also move
the notes its section composes?
- **Conclusion (Jim, 27 Nov 2026):** yes, as option (b). Pitched lines are
  written as intervals from the section's own key, so a song composition
  entry's key override plays the one section in the new key with its
  intervals kept, chromatic notes included. An override keeps the
  section's major or minor; choosing the other mode in F1 prompts for a new
  section, which the program makes by a diatonic transposition for the
  musician to edit. Tracks declare `notes pitched` or `notes midi_note`;
  `midi_note` lines are never transposed. The full conclusion is in Song
  Notation Q35.
- Context: the composition can play a section in another key
  (`"Chorus" key D major`). Chord numerals follow the key; composed notes do
  not (Song Notation, section 5: "The notes the section writes are not
  transposed").
- Found: in `songs_canonical/composer/composer_demo.song` the chorus,
  composed for C major, plays in D major with its bass still on F2 and C2
  against G and D chords; the staff shows the naturals. Reusing a section in
  another key works for the harmony and breaks the bass.
- Options: (a) an entry's key moves the section's composed notes by the
  interval between the keys; (b) a notation for notes as scale degrees (a
  bass of `1 5 1 3` that follows the key): composition by intervals in the
  file itself; (c) keep it and warn. The draft does (c) in F1 Arrange
  Song Sections, and moves notes with the key when the section's own key is
  changed (F2 Compose Sections).
- Continued (Jim, 26 Nov 2026): Song Notation Q35 records the feature
  wanted: a key change that also rewrites the written notes of every coupled
  line, not only the bass, each note kept on its scale step. How to implement
  it is open there.
- Raised: Claude, building the editor draft, 23 Nov 2026.

**Q2 (CLOSED, Jim, 28 Nov 2026):** Should a track declare that its
pitch is fixed (a beat pulse), instead of the editor inferring it?
- **Conclusion (Jim, 28 Nov 2026):** option (b), the declarative method. A
  beat pulse is a `notes midi_note` track, which is never transposed, so
  nothing about its pitch is inferred.
- Context: a beat pulse's pitch picks a device's gate, so moving a section's
  key must not move it.
- Found: the draft leaves alone any mono track that plays one and the same
  pitch throughout the section, the notation's own description of a beat
  pulse (Song Notation, section 5).
- Options: (a) keep the inference; (b) a track attribute such as
  `fixed_pitch`. Recommendation: (b), so nothing is guessed.
- Continued (27 Nov 2026): the conclusion of Q1 (Song Notation Q35) makes
  every voice track declare `notes pitched` or `notes midi_note`; a beat
  pulse is a `notes midi_note` track, which is option (b). Left open for
  Jim to close.
- Raised: Claude, building the editor draft, 23 Nov 2026.
- - ANSWER: Nov 28:  CLOSED; accepting the declarative method.

**Q3 (CLOSED, Jim, 29 Nov 2026):** May the render crate read the
composer's session for V1?
- **Conclusion (Jim, 29 Nov 2026):** neither option as posed. Architecture
  A-5 is rewritten: the one program streams to the MIDI devices and renders
  to the screen, kept in step, and the editor uses both; A-6 is removed.
  Every renderer takes a defined rendering interface, plain data types
  stating what is to be rendered. The composer and the player produce it
  with no knowledge of how it is drawn, and a renderer for another
  environment (a browser, more windows or panels) takes the same interface.
  The render crate's reading of the composer's session is replaced by that
  interface. The crate design follows ordinary separation of concerns:
  clear interfaces, no calls into another part's internals.
- Context: the Architecture says the render crate takes a surface and the
  published stream only.
- Found: the editor's screen is rendered from the composer's session (its
  timeline, selection and library rows), so `render` depends on `composer`,
  which has no window, file or thread.
- Options: (a) accept it for V1; (b) define the display stream as its own
  type first. Recommendation: (a), revisited before other clients.
- Raised: Claude, building the editor draft, 23 Nov 2026.
- Answer Nov 28: The architecture says this "The render crate takes a drawing 
  surface and the published stream — nothing else: no windowing, files or
  threads inside it. That keeps layout testable without a GPU,
  and keeps later options (a browser client, more windows) as wiring 
  rather than rewriting."; the render crate needs to take input from
  what what is needed by the music editor and the player; I expect that
  this is coupled and there will be dependencies. What I expect in the software
  is that a different rendering environment) will have a different renderer 
  created for that environment with the same data flows into it. So the 
  important thing is to have a clear interface to the renderer from the 
  outset in the software; in the future it may be required to render
  to any display technology.  So the issue is not about "dependency";
  the design intent is to structure the software communication such that the
  composer or player or any editor has no knowledge of the how something renders. 
  Consider a multi monitor setup, the application layer will (could) eventually
  need to have different window targets, or panels within windows and so on; 
  this means that the Ux aspect of the software drives requirements into how
  and the capabilities of the renderer. The issue I see is that "published stream only"
  is hugely vague (!). 
  

**OPEN_QUESTION Q4 (2026-11-23 14:00):** Are the starter progressions added
to `library/Progressions.library` correct?
- Context: the library held only the minor blues, so browsing had nothing to
  show.
- Found: the draft added the rest of the EFS-7.1 starter set: the 12-bar
  blues, quick change, jazz blues (with the ii–V into IV, the ♯iv°7 and the
  VI7 before the turnaround), 8-bar blues, ii–V–I major and minor, I–vi–ii–V
  and I–V–vi–IV.
- Options: Jim checks the forms, the jazz blues especially.
- Raised: Claude, building the editor draft, 23 Nov 2026.
- Response Nov 28: The libraries are hugely incomplete (both of them). 
  Consult the internet and enrich them. I have a book called "the Guitar
  Grimoire, Progessions & Improvisation by Adam Kaqmon (I think it is "q"),
  that provides many examples. This can be enriched over time, but to start, 
  for the purpose of testing we should have the most common time signatures (4/4, 
  3/4, 6/8 and say 5/4) and both major and minor modes (examples for each). 
  It is most helfpul if the LLM can create some versus me later typing.

**Q5 (CLOSED, Jim, 29 Nov 2026):** Is it acceptable that an edit
rewrites the whole line in the song text?
- **Conclusion (Jim, 29 Nov 2026):** no. The editor works bar by bar on the
  line's composed elements: an edit changes in the song file only the
  element it touches, and the functions, repeat signs and comments around
  it stay as composed. F3 renders what is composed (EFS-5.12): a repeated
  passage once, with its repeat signs, the playhead returning to its start
  with the pass shown (`2 of 4`); a function as its text on the line or
  space of its pitch, the staff line broken for the text on a line, the
  bar widened to fit; a function with no pitch before it (its elements
  name their notes, `fitQ(P4:e M6:e P1:e)`, or it takes them from the
  sample source) in the second space from the top with no notehead. No
  line type is added and the song file is unchanged. Functions are part of
  the composed line, not of apply. The summary strip at the top keeps
  repeats written out (EFS-1.6), so each entry is as wide as it plays.
  MusicXML and LilyPond export are lower priority and never limit the
  notation. To test: functions on both `notes pitched` and
  `notes midi_note` tracks (`songs_canonical/function_form/function_notes.song`
  covers pitched tracks only).
- Context: every edit composes new song text, read back before it is taken.
- Found: the line an edit touches is composed again in a regular form (four
  bars to a text line, lengths only where they change, `/` for the same
  chord or note). Comments between that line's text lines are lost, and
  repeat signs (`|% %|`) and `euclid(...)` come back written out; a `fit`
  group that is not a triplet is refused with a message to edit the text.
  Lines the edit does not touch, and all comments around them, stay as
  composed.
- Options: (a) accept; (b) keep the line's own layout where its bars did not
  change, which is a larger piece of work.
- Raised: Claude, building the editor draft, 23 Nov 2026.
- Response Nov 28: It is very important to know that the various annotations
  for the function groups, euclid, trp, fit etc. are expected to be shown
  on the lines being editted, not just or purely proper staff notation.
  Instead what I propose is to use notes to represent pitches; note symbols
  to represent durations as in normal staf note/rhythm notation BUT also
  allow for the much more flexible embedding of the text of the functions
  and various modifiers. Note that the functions can freely space sounding
  elements in time (or modifiers such as dynamics) in ways that standard
  music notation would become a mess (complex fractional note durations).
  I see no issue at all with embedding text amongst the notes for the various
  line types to make it clear the function of the line and to make the 
  song lines readable and where the intent is one to one with what is
  written.  A secondary issue is how would one represent this in lilly or 
  music XML and my answer is that I don't care that much since the whole
  point of this software is to "breadk out" of the limitations imposed
  by standard notation.   The way to deal with the conflict is that music
  composed or reducable to pure notation can still be an input to the exporters
  but that we would never limit the capabilities of the software based
  on "standard notation".  If I want to compose something, say "classically",
  I would just avoid use of our enhanced capabilities.  I do see the possibiliyt
  for a UI function which adds a "rendered" line that -- attempts -- to 
  display only the standard notes and I, presently, expect this to be of 
  very low utility since there will be prominent and common use of the 
  existing functions as well as a significant expansion (for example: adding
  in arpegios or weird swing modifiers or whatever is imagined).

**Q6 (CLOSED, Jim, 29 Nov 2026):** Should Esc no longer quit?
- **Conclusion (Jim, 29 Nov 2026):** Esc does not quit. Closing the window
  or Song → Quit quits, asking first when there are unsaved edits. Ctrl+Q
  is removed as a quit key (`crates/app/src/key_map.rs`, the menu in
  `crates/composer/src/shell.rs`, and `README.md`), in the next software
  step.
- Context: the spike quit on Esc.
- Found: in the editor Esc drops a preview or a bar range; Ctrl+Q quits, and
  asks again when there are unsaved edits.
- Options: (a) keep it so; (b) Esc quits when there is nothing to drop.
  Recommendation: (a), so a quick Esc never closes the editor.
- Raised: Claude, building the editor draft, 23 Nov 2026.
- Response Nov 28: Esc should no longer quit. Closing the window can quit,
   Song menu -> quit can quit.  CTL-Q is to be removed as a quit function; 
  it is a bad idea.

**Q7 (CLOSED, Jim, 17 Dec 2026):** Page turn. While playing, the bar where
the play started stands at the left edge; when the playhead passes the
last bar in view, the strip turns a whole page and the next page starts
with the next bar. The bar count across may be odd.

Asked 2026-11-23 14:19: How should the staff move while
playing?
- Context: while editing, the selected section now starts at the left edge
  and a longer one turns whole pages from there; the strip moves only when
  the selection moves to another section. While playing, the strip still
  uses the half shift. Jim's goal for playing: fewer jumps, the eyes kept on
  one fixed place on the screen and the music scrolling into it.
- Found: the specification names two advance methods, both selectable while
  playing (EFS-1.8): *rewrite in place* and *half shift*. A steady scroll
  past a fixed reading place would be a third.
- Options: (a) a continuous scroll with the playhead fixed, for example a
  third of the way across, which keeps more than half the strip ahead
  (EFS-1.7); (b) rewrite in place, where nothing moves but the playhead;
  (c) keep the half shift. To be tried on the instrument.
- Raised: Jim, in the editor review, 23 Nov 2026.
- Update: Nov 28 - this is an important concern but is "just" an 
  optimization; we will work on functionality before optimization.
  However, I believe (i.e. it is a guess) that two modes could be
  implemented and switched according to preference; one musician may prefer
  the music to write new at the left only after the play head has moved right,
  and another may prefer, say 1 bar on the left with the music scrolling into
  to it; these are playback visualization modes. Note that I expect more modes 
  to be specificied, for example a multi line display like a typical music
  score with "page turns", and where line types are marked to be displayed or
  filtered out.    Or even a "conducter" view.  Most of this lies in the realm
  of the player viewing capabilities and we can add more capability later and 
  priority now is for completion of composition and editting functionality and
  to complete all the other song_notation requirements first.

**Q8 (CLOSED, Jim, 29 Nov 2026):** Should the specification let the
musician choose how many bars fit across?
- **Conclusion (Jim, 29 Nov 2026):** yes. The musician zooms the editor's
  staff (EFS-5.13). Zoom scales both directions together, noteheads,
  symbols, text and spacing, and stops at the smallest size the screen
  renders legibly (EFS-1.12); bars widen to make room for symbols
  (EFS-1.5). A section that does not fit across at that size continues on
  the next line, as sheet music does. Today's zoom, which narrows only the
  horizontal spacing, is replaced. The player's view modes come later
  (Q7).
- Context: the specification sets bars across by screen size and
  resolution, down to a legible minimum (EFS-1.12).
- Found: the editor lets the musician make the staff's bars narrower or
  wider (Ctrl+- and Ctrl+=, about half to 2.4 times the usual width;
  narrower than half, eighth notes crowd).
- Options: (a) the specification allows it, within the legible minimum;
  (b) the editor only, not the player's strip.
- Raised: Jim's request for more bars in view, 23 Nov 2026.
- ANSWER: Nov 28: The software should zoom such that the musician decides legibilaty;
  Currently the "zoom" compresses the horizontal axis but not the vertial;
  this results in crowded bars and since the notes didn't also scale many
  overwritten impossible to read notes. So the specification should be to 
  optimize the legibility at what ever zoom scale is there; and considering that
  the monitor used may vary (including wide screen 3440x1440p monitors) it 
  is reasonable for the musician to expect many bars to fit.  Further, 
  if a line cannot fit beyond minimum visibility (we can set some minimum font
  size for the notes, perhaps),  then the line should wrap to the next like 
  standard sheet music does. During playback we will have to do further optimizations
  to reduce eye movement but the first priority is to have an effective editor
  acknowledging that some section bar counts could be higher given repeats.


**Q9 (CLOSED, Jim, 29 Nov 2026):** How is a line composed that takes
its sample source from the lead?
- **Conclusion (Jim, 29 Nov 2026):** every uncoupled line has its own
  `sample_source` line, which may say `from_lead` to take the lead line's
  sample source for the whole line (Song Notation, section 5, "Sample
  sources and uncoupled lines"). From a chord the line takes its root; from
  an interval, that interval. In a section where the lead has no
  `sample_source` line, the song does not load, with the existing load
  error. Rules per bar or below (an arpeggiating sampler) are later. Built
  after direct editing; when it is built, settle which octave the root
  plays in.
- Context: a bass or other voice may take what it plays from the lead line
  instead of from a source of its own: the musician composes only its
  rhythm, and it follows the song's harmony. Every song marks one track as
  its lead, so such a line always has a source.
- Found: the notation has no way to compose this yet; a rhythm line with no
  `sample_source` line of its own is refused when the song is read. The
  editor's source row already names the origin (*own*); it would read
  *lead*.
- Options: the words in the song file (for example
  `line "Bass"  sample_source lead`), and what the line takes from a chord:
  its root, as B (bass from roots) does, or a chord tone chosen another way.
- Raised: Jim, in the coupled and sampled review, 23 Nov 2026.
- Response Nov 28: let's require each decoupled line to have its own
  sample_source line. And the sample_source line may have an attribute,
  for the entire line to instead use the lead's sample source line but
  only in the case it has one.  And then the derivation of the note from
  that is, for now, specified at the line level; Root of the Chord if a chord,
  an interval if an interval; later we can add bar by bar or subbar sampler
  rules but that is future capability (imagine a sampler that arpegiates).

**OPEN_QUESTION Q10 (2026-11-23 15:22):** What does each play mode of a
sample source do, and how is it composed?
- Context: today a source has one play head that moves bar for bar with the
  rhythm (Song Notation: "One play head at first"), so every source is
  *static*: its derived notes are known and shown. A source is meant to
  march: bar step, note step, pendulum, random, and others the musician
  defines.
- Found: the source row already names the mode (*static*). While a source
  marches, the derived notes shown are only its starting notes, labelled so.
- Options: to settle for each mode: what moves it along (each bar, each
  rhythm element, its own clock), where it starts, what it does at a
  section's repeat and at the section's end, and how it is composed in the
  song file.
- Raised: Jim, in the coupled and sampled review, 23 Nov 2026.
- Response Nov 28: defer until after song_notation is fully supported. 
  I anticipate several mechanisms (march by n bars every x bars),march by 
  beat multiplication or division, some sort of ping pong mode. We could 
  have a march each repeat; OPEN_QUESTION is that the design needs to 
  be establised and written into Song_Notation; DEFERRED.

**OPEN_QUESTION Q11 (2026-12-12 22:50):** How does the musician compose the
bass staff of a grand-staff track on its own?
- Context: a grand-staff track has one line of notes. Each element (a note
  or a chord) is one column spanning both staves, and the renderer puts each
  note on a staff by its pitch: middle C and up on the treble staff, below
  middle C on the bass staff.
- Found: so the selection cannot be on the bass staff alone. A note reaches
  the bass staff only by its pitch, moved down by octaves or typed as text
  with E (for example `C3:q`). Both staves always share one rhythm, so a
  left hand holding a whole note under right-hand quarter notes cannot be
  composed.
- Direction: a voice layer per hand on the same track. Song Notation already
  leaves to the renderer where a voice layer crosses to the other staff of a
  grand staff.
- To be settled together with the voice layers gap: voice layers 2 and up
  are not yet drawn or edited.
- Raised: Jim, testing the Nov15_features song, 12 Dec 2026.
