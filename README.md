# Live Lead Sheet

A live lead sheet for improvising: it plays a song (chords, rhythm, bass)
to MIDI instruments and shows key, meter, chord names and voicings on a
staff, with the bars ahead in view. See `docs/Concept/Concept Brief.md`.

Revision 25 — 2026-12-12

## Requirements

Build and run on Linux (X11) with the packages listed under "Development
environment" in `docs/Architecture/Architecture.md`:

```
sudo apt install build-essential pkg-config libasound2-dev \
     mesa-vulkan-drivers libvulkan1 vulkan-tools xclip
```

`xclip` is used only to copy a message to the clipboard (a click on it, or
the message list, Ctrl+?); the program runs without it, and the copy says so.

## The program

```
cargo run --release -p app -- [SONG_FILE [STUDIO_FILE]]
```

With no arguments the window opens with no song; File, Open song... (Ctrl+O)
shows a folder browser, drawn by the program, that lists folders and `.song`
files (a folder holding a song of its own name opens that song). A song given
on the command line opens in the editor (the first draft; see `docs/Architecture/Editor
Draft.md`; every key at a glance in `docs/Architecture/Editor Keys
Cheat Sheet.md`; what it cannot do yet in Editor Draft, section "Left out of this draft"), with the libraries in `library/`,
and plays through the studio file of the same name beside it (`Demo.song`,
`Demo.studio`); a second argument names another studio file. A song without a
studio still opens with playing off. A song or studio with mistakes opens the
repair view instead: a list of each mistake with its file, line number and the
line itself, with playing and editing off until the list is empty (the terminal
lists the mistakes too). Edit a line (E, or double-click), insert a line after
it (I) for something missing, toss it (T), or toss every problem line (Ctrl+T,
asks first); a tossed line is noted in the comment block at the top of its
file. Ctrl+Z undoes. Ctrl+S writes the changed files, and when both then read
cleanly the song opens. The terminal lists the MIDI output ports to
connect (MIDI router or `aconnect`); they stay open while the program runs.
The song file is only written by Ctrl+S; a change made to it in another
editor is loaded within a second when there are no unsaved edits here. The studio file is watched the same way (`tune_delay.sh` rewrites it while the program is open): a change made elsewhere is read within a second, and the MIDI output is opened again if the ports changed. When there are unsaved studio edits here the outside change is not loaded: a message says so, and Ctrl+S keeps the edits here and replaces the file's changes. A changed file that does not read leaves the earlier studio in place, with a message.

Five modes, in the order of the song's hierarchy, each render their own view,
open their own library tab and say where an edit goes; the header always
shows "Editing: …", what an edit changes now. A song always opens in F1:

| Key | Mode | Works on | View |
|---|---|---|---|
| F1 | Arrange Song Sections | the `song_composition` block, and nothing else edits it: the song's starting key, meter and tempo, key and tempo change lines, and the entries (section, plays, the entry's own key and tempo); new sections are made and named here, not composed | one row per line of the block, with each entry's bars and harmony to the right as derived values |
| F2 | Compose Sections | one section as a block of lines and bars: its key, and the notes and chords of a selected block moved by interval | the section's lines as lanes, the selected block shaded |
| F3 | Section Editor | the music on a section's lines, note by note, and its bars | the staff, with the lead's chord symbols and numerals above |
| F4 | Song Harmony | the lead line's chords | every entry's bars with chord symbols and numerals |
| F5 | Track Harmony | one track's own harmony: a sampled line's source, or a chord track's chords | the staff, the selected bars shaded |

Each track's line is composed **coupled** (each note or chord with its own
length) or **sampled** (a sample source holding the pitches or chords, and a
rhythm line of `?:q` elements that takes from it). The staff renders each in
its own form and labels it: a coupled line as one staff, a sampled line as
its source row (with the source's origin and play mode), its rhythm line,
and a staff of the derived notes. An applied rhythm plays a coupled line's own
notes or chords, or goes to a sampled line's rhythm line; an applied
progression goes onto a coupled line or into a sampled line's source. Only a
track with no line yet takes the lead's harmony. C (or a click on the track's
form label) changes the form, asking first.

In F1 the rows are the lines of `song_composition` in the order written:
"Song starts in" (key, meter, tempo), "From here on" (a key or tempo change
for every entry below it), and the entries. Each entry's Key and Beats/min
show what it plays, with a faint word saying where the value comes from:
`entry` (its own line), `section` (the section's own setting: for the key,
`use_section_key_default` or a section key with no key line above; for the
tempo, `use_section_tempo_default`), or `current_song_key` /
`current_song_tempo` (the composition: the start or the last change line
above). The count-in plays the current song tempo. The song file's
reader takes them in that order, so F1 shows what the player plays. The
meter of an entry is its section's; F1 changes it only while the section
holds nothing but rests (a new section), otherwise in the Section Editor.

| F1 control | Does |
|---|---|
| Up/Down, Left/Right, or a click | Choose a row and a cell. Below the composition, under the heading Sections, is the sections list: one row per section with its name, key, meter and tempo as written, and its bars, count-in and how many entries play it. The row chosen decides what F2, F3 and F4 show: an entry row, that entry as it plays (its key and tempo); a section row, that section as composed (its own key, its notes as written), whether or not an entry plays it. In that composed view no entry is selected, so a command that acts on an entry asks for an entry row first. On a section row, Enter on a cell (or K, T, S) opens the section settings form on that field, and Shift+Delete deletes the section after asking (Delete alone deletes nothing there) |
| Enter, or a click on Key, Meter or Beats/min | Edit the cell: the key dialog (as K), the meter picker (upper and lower figures, or a common meter), or the tempo dialog (as T); a second click or a double-click on a section's name renames the section and every entry that plays it |
| + / - | Plays (at 0 the entry is left out, `repeat 0`), or the tempo by 1 beat/min |
| Delete | On an entry's Key or Beats/min, take off its own value or its use of the section's, so it plays the current song key or tempo; on a change line's value, take it off (with neither left, the line goes) |
| Alt+Up/Down | Move the row up or down; on a section row, move the section among the sections |
| N or Ins | The new-section form: name, meter, Bars (how many empty bars to start with, 1 or more), its key (starting as the key in force there), tempo of its own (or none), count-in. The section is written with that many bars of rest on the lead track and an entry after the selected row (from the sections list, at the end of the song); its bars are composed in the Section Editor (F3) |
| S | The section settings form for the selected entry's section, or the selected section row's, filled as it is written: name, meter, its own key (Delete: none of its own), its own tempo (empty: none of its own; it plays where an entry asks for it; a tempo in beats/s is kept unless retyped), count-in. ↑ ↓ (or Tab) move through the fields to Accept and Cancel, ← → between those two; Enter on Key opens the key grid under it (arrows, Enter puts the key in the field, Esc goes back); a new key, major or minor, moves the section's notes and numerals with it, as the key dialog does, while adding a key where there was none or taking it off writes only the key. Enter elsewhere, or Accept, writes what changed where it stands; the song file's reader checks the result (count-in only on the first section played, with no key of its own; every other section needs a key). The meter changes only while the section holds nothing but rests |
| Shift+Delete | Delete the selected row: an entry or a change line (the section is kept); on a section row, the section and every entry that plays it, after asking (Ctrl+Z undoes) |
| E | "Add an Entry to the Song", after the selected row: Key or Tempo change (a form: Key from the key grid, Tempo typed; either may be empty, not both; Accept writes it) or a section the song already has |
| K | The selected row's key dialog (Shift makes no difference in F1). On an entry: Plays, a radio button group (← → move between the buttons, Space selects one): `entry` (plays the Entry Key), `section` (`use_section_key_default`; an entry that writes nothing also plays its section's key, unless a key line stands above it) or `current_song_key` (`use_song_key`: the key line above, else the song's starting key). Entry Key (Enter opens the key grid; any key; None selected until one is chosen; Accept with `entry` and none says Select Entry Key). Section Key (Enter opens the key grid; any key, major or minor): the section's own key; Accept moves the section to it, its notes and numerals with it. No copy of the section is made. In the coloured grid ← → move along a row, ↑ ↓ to the major or minor row, Enter puts the key on the line and Esc goes back to the line. The current song key is shown in lighter grey; the key grid is always shown, grey with no key marked until a key is being chosen. ↑ ↓ also reach Accept (writes every change as one step) and Cancel (writes nothing; so does Esc). On the start or a change line: its key, chosen in the same grid |
| T | The selected row's tempo dialog. On an entry: Plays, a radio button group (← → move between the buttons, Space selects one): `entry` (plays the Entry Tempo), `section` (`use_section_tempo_default`; not while Section Tempo is empty) or `current_song_tempo` (nothing on the entry). Entry Tempo and Section Tempo are typed in place (digits and a point, + and − by 1 beat/min; empty is none). The current song tempo is shown in lighter grey. ↑ ↓ also reach Accept (writes every change as one step; with `entry` and no Entry Tempo it says Type Entry Tempo) and Cancel (writes nothing; so does Esc); ← → move between them. On the start or a change line: its tempo |
| `"` | Write the entry again after itself (on a section row, `"` asks a name and writes a copy of the section after it, with no entry playing it yet) |
| Esc | Close the open dialog without changing anything |

| Control | Does |
|---|---|
| F1 to F5 | The mode (above) |
| Ctrl+`-` / Ctrl+`=` (or Ctrl+wheel) | Staff: narrower bars, more across / wider bars, fewer across. While editing, the selected entry starts at the left edge (a longer one turns whole pages from there); while playing with Follow on (F) the staff turns a whole page when the playhead passes the last bar in view |
| Arrows | Move the selection: entry (F4), bar (F2, F4, F5), line or track (F2, F3, F5), note (F3: round the selected section, from its last note to its first and back); in F1 see below. On the staff, when the tracks do not all fit, they scroll one at a time as the selection leaves the view, the lead with them; an up-and-down arrow in both lower corners says tracks are out of view |
| PageUp / PageDown, Ctrl+Left / Ctrl+Right | The previous / next section of the composition, PageUp / PageDown in every mode (also Ctrl+Left / Right in F1, and S then Left / Right in F3; in F2, F4 and F5 Ctrl+Left / Right do nothing); in the composed view, the previous / next section in F1's sections list, still as composed. In F3, Ctrl+Left / Right step to the previous / next bar and Ctrl+Shift+Left / Right widen the selection by whole bars |
| B, then a key (F3) | The selected bars: Left / Right move them earlier / later, Ins / Shift+Ins insert a bar of rests after / before (before a repeat's first bar, outside the repeat; Alt+Ins puts it inside, as the repeat's new first bar), D deletes them, `"` duplicates them, R puts repeat signs round them or takes them off, + / − one play more / fewer of their repeat. The keys are listed along the bottom while B waits; Left, Right, + and − may be pressed again; Esc or any other key ends it, and that key does nothing |
| Shift+Left/Right | Widen or narrow the bar range, to either side of the bar it started from (F2, F4, F5). In F2, Left/Right go round the section, from its last bar to its first and back; F2's title names the entry, the section it plays and where its key comes from |
| Shift+Up/Down | Move the selection a semitone (F2: the notes and chords of the selected block) |
| Ctrl+Up/Down | Move it a scale step: a note to the next scale note, a chord to the next degree's chord (F2: the selected block) |
| Ctrl+Shift+Up/Down | Move the selected note to the next tone of the lead's chord at that beat, up or down (F3). In F2: widen or narrow the block over lines, and Ctrl+Shift+Left/Right over bars |
| Alt+Up/Down | Move notes an octave (F2: the selected block). A chord moves at most one octave from where its clef places it; F2's cells show a chord's shift (+P8, -P8) and 8va or 8vb over notes under an octave sign |
| Alt+Home / Alt+End (F2) | Select the whole row (the line across every bar) / the whole column (the selected bars on every line). Esc goes back to one bar of one line. The selected block is shaded on its own lanes only |
| F | Follow on or off, in every mode. On, a FOLLOW badge shows, and while playing the selected entry moves with the entry playing, so the editors follow the music (a loop included) and the staff turns its pages. Several entries selected with Shift+PageUp, Shift+PageDown or Shift+click stay selected, so L can loop them while playing; Follow goes on once one entry is selected again (Esc, a click, PageUp or PageDown). Off, the editors stay on the selected entry while playing. Off when the song opens; not written to the song |
| K / Shift+K, G / Shift+G | The key up/down a semitone, or by a fifth, keeping its major or minor. In F2, the key the selected entry plays: an entry with its own key or under a key line gets its own key, one step on, and the section's notes stay; an entry that plays its section's own key, or a section as composed, moves the section's key and its notes, the way (up or down) that keeps them nearer the middles of their staves |
| Ctrl+R (F2) | Restores the song as it was when F2 was opened from another mode, as one edit (Ctrl+Z takes it back). Edits made in F2 stay when F2 is left; each opening keeps the song as it is then |
| O (F2) | Section Only on or off. On, a bright SECTION ONLY badge shows and the key keys move only the section's own key and notes. Off when the song opens; not written to the song |
| Keys F2 leaves out | `[ ]`, T, C, N, `"`, Enter and Shift+Delete do nothing in F2, and Tab says F2 has no library: plays, tempo, new and deleted sections are F1's; a line's form and the section's tempo F3's; the libraries F3's to F5's |
| T / Shift+T | Section tempo up/down 5 beats/min |
| [ / ] | One repeat fewer / more for the selected entry |
| Shift+Delete | Deletes the selected object, in every screen. In F3: the selected line, after asking (a voice track keeps its one line). In F4 and F5: goes to F1 on the selected entry and asks whether to delete its section and every entry that plays it; cancelled, it goes back to the mode it was asked from; done, it stays in F1. F1, the settings dialog and the repair view: below |
| Delete (F3) | Deletes the selected notes, as D does |
| M (F3, F2) | In F2: mutes the tracks of the selected block's lines, or unmutes them when every one is muted already; `muted` shows on the lane's label. In F3: mutes the selected line's track, or unmutes it, for playback only: the whole song, at once, also while playing (a muted track's sounding notes end; unmuted, it sounds again from its next note). `muted` shows under the line's name. Not written to the song; a song opens with nothing muted |
| \* (F3) | On a cue line's cue or rest, and Enter there: the Cue Apply Dialog, which writes a cue into that element (place and length stay the line's) and adds, changes or deletes cue definitions, each with its symbol, a hint of at most 20 characters, and notes of any length (Ctrl+V pastes them, through `xclip -o`). A cue selected on its line shows its name, value and hint on the message line. On a note of a track with cue lines: its first cue line at that note, a rest across the note split to the note's beat and length. On a note of a track with none: the dialog; Apply makes the track's cue line 1 with the cue at the note |
| Note keys on a cue line (F3) | Compose the cue line's cues and rests as notes are composed: ← →, the length keys, `.`, D, Ctrl+C, Ctrl+X, Ctrl+V, ( and E. R makes a rest the nearest cue before it (or the song's first definition) and a cue a rest. A library rhythm applied from the library pane goes to the selected bars of the cue line, each of its notes a cue; a progression is refused there. Notes copied from a voice line and pasted on a cue line give it their rhythm the same way. Keys that change pitches or marks are refused. A click on a cue selects it; ↑ and ↓ keep the beat between lines |
| H (F3) | Hides the selected line (a track's notes, its dynamics line or a cue line), or shows it again: a short dashed row with its name stands in its place, and ↑ and ↓ still stop on it. With the notes hidden, a shown dynamics line keeps a row of its own. The line still plays. Not written to the song; a song opens with every line shown |
| Alt+Home, or a click on a line's name (F3) | Selects the line itself, not a note (on a notes line, the track); its name is framed. Alt+↑ or Alt+↓ then move it: a track among the voice tracks, with its dynamics and cue lines; a cue line among its track's cue lines in the section, which swaps their numbers; a dynamics line moves only with its track. Both are edits, undone with U. ← or → returns to the notes |
| Home / End (F3) | The top line (the lead) / the last line, in the selected bar; End scrolls the last line to the bottom of the view |
| X, U (F3, a bar over full) | X cuts the notes past the bar's end, at any time while it is over full ("Bar is over full; X deletes extra notes."; the message list keeps the bar and by how much). Leaving the bar asks: X cuts, U undoes the changes to the bar, Esc keeps editing |
| S, then Enter | In F3: the section settings form for the section shown, in F1; a new key moves the section's notes and numerals, in either mode, as the key dialog does. When it closes, written or cancelled, F3 comes back. F3's header shows `Section Tempo:` beside the section key |
| Click on `Section Key:` or a `Transposition:` line (F3's header) | `Section Key: C major` shows the section as composed (the line then ends `(as composed)`); below it, one `Transposition:` line per other key the entries play the section in, and a click shows the first entry that plays it so. An entry that plays the section in the other mode (major or minor) refuses edits and Ctrl+C there; edit it as composed |
| A | Accent, marcato, none on the selected note (F3) |
| R | The selected rest becomes a note of the same length (the root of the lead's chord there, on a bass; the chord, on a chord track; on a MIDI note track, the note on the clef's middle line), or a note becomes a rest (F3) |
| Shift+B | The selected mono track plays the roots of the lead's chords |
| C, C again | Change the selected track's line in the section between coupled and sampled; the first press asks. Every note sounds as before; a sampled line whose source changes while a note sounds (track and hold) stays sampled |
| N | A new section after the entry, from the progression under the library cursor (F3 to F5; in F1, N opens the new-section form) |
| Tab | Between the main view and the library browser |
| Up/Down in the library (or the wheel over it) | Browse; each row is shown applied to the selected bars as a preview |
| Enter / Esc | Apply the preview / drop it (Esc also clears a bar range) |
| Esc in F3, on a section whose lines' repeat signs differ | Replaces the repeat signs with the bars written out, in every line that has them, so each bar on screen is a bar of the song text; nothing that plays changes, and it is unsaved until Ctrl+S. Until then F3 shows each line's own repeat signs in red on its staff, tints red the bars a line's repeat plays again, and refuses note and bar edits there ("Press Esc first"); the song is not played; and opening the song names the sections in the footer and the message list |
| Space | Play from the selected entry, or stop; with a loop marked (L), plays the loop round and round instead; plays the preview when one is shown. While playing, an edit that keeps the song's length and tempo (notes or chords moved, a progression or key changed) is heard at once, each changed note from its next start; one that adds or removes bars or plays, or changes a tempo, is heard from the next Play. From the composed view, plays the first entry that plays the section (the editors then show that entry), or says "Add the section to an entry to play." Refused, with the sections named, while a section's lines' repeat signs differ (Esc in F3 settles it) |
| Shift+Space | Play from the start (leaving the composed view), loop or not |
| L | Adds the selected entries to the loop, or removes them when every one is in it already (from the loop's first or last entry only). The loop is one run of neighbouring entries, outlined on the form strip and labelled LOOP; it stays while other entries are selected and edited. With a loop marked, Space plays it round and round; a loop that plays goes on without a break when it changes, and comes round at its new end (an entry playing that is taken out of the loop plays to its end first). Shift+L removes the whole loop at once, whatever is selected. A loop removed while it plays (L or Shift+L) lets the song play on to its end. Not written to the song |
| Shift+click on the form strip, Shift+PageUp / Shift+PageDown | Select several neighbouring entries: from the selected one to the one clicked, or one entry wider or narrower at a time; they are shaded on the form strip, and the editors show the entry clicked. A plain click, PageUp / PageDown or Esc goes back to one entry |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Ctrl+O | Open a song (the folder browser); asks first when there are unsaved edits |
| F10, or a click on File | The File menu: Open song, Save, Quit. Up/Down and Enter choose, Esc closes. In the folder browser Up/Down choose, PageUp/PageDown/Home/End jump, Enter opens a folder or song, Backspace goes up a folder, Esc cancels; the wheel scrolls the list (a bar shows where you are, and a click above or below its thumb moves a page) |
| Repair view: Up/Down, PageUp/PageDown, Home/End, the wheel | Choose a problem; the wheel scrolls the list |
| Repair view: E or Enter, I, T or Shift+Delete, Ctrl+T, Ctrl+Z | Edit the line (type, Enter accepts, Esc cancels); insert a line after it; toss it; toss all (asks first); undo |
| File, New song... (Ctrl+N) | Asks first when the open song has unsaved edits. Then the folder browser: the new song lives in a folder named for it, so make or choose that folder. N asks for a name and makes a new folder inside the folder shown (the browser goes into it); U or the Use this folder button chooses the folder shown, and writes `Name.song` (a clock track and a lead Keys track with one bar of rest), `Name.studio` (no ports yet; add them in Settings) and `Name.toml` (a MIDI router configuration with no ports or routes yet), named for the folder. A folder that already holds a song is refused. C (or Copy song) on a song folder asks for a name and makes a copy of that song in a new folder beside it: `Old.song`, `Old.studio` and `Old.toml` are copied as `New.song`, `New.studio`, `New.toml`, other files keep their names, and the song's own title inside is not changed (change it in Settings). Refusals are one sentence; clicking the message copies it. The new song opens at once |
| File, Settings... (F6 is its shortcut) | The settings dialog, in two panes side by side. Left, the song: the title, the chord numeral standard, and each track's name, type, notes, clef and lead. Up/Down choose a row; Enter edits it (type the text, Enter accepts, Esc cancels; on the numerals row Enter or Left/Right switches between key dependent and major referential); T opens the choice of types along the bottom of the dialog, C the choice of clefs and P the choice of notes (`pitched` or `midi_note`; a track with lines cannot change its notes, since pitched notes follow the key and MIDI note numbers do not) (Left/Right choose, Enter takes it, Esc puts it away; a type that cannot be taken says why as it is passed over; or click an option, double-click to take it); L makes the track the lead; V names a voice layer (type the layer's number, a space, and its name, e.g. `2 Inner`; the number alone clears the name; the names show in the Layers column); Ctrl+Up and Ctrl+Down (or the Up and Down buttons) move the track one place among the tracks, and the chosen row follows it; N adds a track (a poly voice, named by typing) and then opens its type choice. A red ! at the right of a track says the studio lacks what the song needs of it; the studio pane says what (a track with no output, a missing channel, a destination or port not in the studio). Shift+Delete asks, then removes the track. A track the song still uses (it has a line in a section, or a cue sends to it) cannot change type or be deleted: the dialog says "Remove the song's use of the track, then retry", and does nothing else. Renaming a track renames it everywhere, and in the studio file, which is written with the song by Ctrl+S.  Tab moves between the two panes. Right, the studio file: the studio's name; its ports (add, rename, remove one no track or destination uses); the output of the track chosen on the left (port, channel, its seven velocities softest to loudest — minimum, still softer, softer, normal (`mezzo_forte`), accent, marcato, maximum — octave offset, retrigger gap, delay trigger; a track with no output can be given one, and Shift+Delete on a setting removes the output). A mark velocity shows "relative" when the studio gives none; typing nothing makes it relative again, and typing nothing for the minimum or maximum puts back 6 or 121. A velocity outside the range, or louder than the one above it, is not taken: the dialog shows the studio file's own message, e.g. "accent 127 is above maximum 121. Lower accent or raise maximum."; and the cue destinations (add, rename, port, channel, remove). Enter on a setting types a new value (or steps a port to the next one); Enter on an add row types a name; Shift+Delete asks, then removes. A destination a cue still sends to cannot be renamed or removed, and a port in use cannot be removed: the dialog says "Remove the song's use of the destination, then retry", or the same for the port, and does nothing else. A song with no studio file shows "Create a studio"; the file is made by Ctrl+S. Studio changes are written by Ctrl+S with the song; changing the ports opens the MIDI output again. Esc closes |
| Click on a message (the footer, or the one in the song settings dialog) | Copies the whole message to the clipboard, with "Message copied" shown in the menu bar. Needs `xclip` (`sudo apt install xclip`); without it the click says so |
| Ctrl+? (Ctrl and the / key, with or without Shift) | Opens the message list from anywhere, over any screen or dialog: the last 10 messages the program said, from every screen and dialog, newest first, each with its time (UTC). The F3 note on bars written out is in it too, and each problem of a song sent to repair, in full. Up/Down choose (the chosen message is shown in full below the list, with where the program was when it was said: the screen, the song, the section, bars and track selected, and any hints of the cause); Enter, C or a click on a row copies that message with its context; A copies all of them; Esc or Ctrl+? again closes. For pasting a message word for word into a bug report. Needs `xclip` |
| File, Save as... (Ctrl+Shift+S) | The folder browser: choose or make (N) the folder for the song, then U or the Use this folder button. The song (with unsaved edits), its studio (with unsaved studio edits) and a copy of its router configuration, if it has one, are written there under the folder's name, the song's title becoming that name, and the window then edits the new files. A folder that already holds a song is refused |
| Ctrl+S, Ctrl+Q | Save; quit (asks first when there are unsaved edits) |
| Click | Select an entry, bar, track, note, mode, tab or library row; use the menu and dialogs; double-click a library row applies it; click a track's form label to change it (twice) |

## Tests

Every song and studio that a test uses (the unit tests, the integration tests and
`song_notation_test`) is a file under `songs_canonical/`, in a folder named for
the test that reads it (`song_file/`, `studio_file/`, `studio_writer/`, `repair/`, `song_settings/`, `sample_source/`,
`legato_mark/`, `tie_plan/`, `tie_edit/`, `note_spelling/`, `lilypond_export/`, `song_notation_test/`,
`count_in_and_verse/`, `chord_inversion/`, `layer_merge/`, `dynamics/`,
`octave_annotation/`, `tempo_change/`, `meter_marks/`, `tempo_marks/`, `minor_key/`, `progression_library/`, `function_form/`, `line_places/`, `composer/`, `composed_bars/`, `differing_repeat_signs/`, `timeline/`, `tempo_mark_edit/`, `section_tempo/`, `dynamics_edit/`, `dynamics_placement/`, `octave_signs/`, `time_signatures/`, `line_menu/`, `cue_line_keys/`, `cue_dialog/`, `voice_lines/`, `meter_change/`, `sender/`). Each file starts with two comment lines: which test reads
it, what case it is, and for a bad file, what the loader must say. A test checks
exactly what its file says, so edit a copy in `songs/` to experiment, not the
canonical file.
The rhythm library tests (`rhythm_library.rs`, `rhythm_notation_test`) work the same
way, with `.library` files in `rhythm_library/` and `rhythm_notation_test/`.

```
cargo test
```

`cargo test -p sender` runs the sending loop (the code that plays a song to the
MIDI output, for the text player and the window alike) on a recording output
with a simulated clock: played whole, from a later bar, stopped, looped,
told to play while playing, played again and again, and played to its end.
It needs no MIDI hardware. After each play the program prints, in the terminal, how many events it handed to ALSA late and its longest pause between looks at the clock (`Sender: ... events handed over, N late ...`); a late event also shows as a message on the screen.

## Checking and measuring programs

Each one's options are in the doc comment at the top of its source file.
A name ending in `_test` is a test, not part of the product; each test
has its own folder under `examples/`, with `main.rs` and an
`explainer.md` (what it proves, findings, how to run it, date).

**Looking at a screen without opening the window.** The `screen_preview`
example (second row below) draws one frame of the editor, or of one dialog,
on the CPU and writes it to `scratch/screen_preview.ppm`. It is for checking
layout: alignment, overlapping text, what a dialog shows. It is a still
picture, so typing, clicking and scrolling do not happen in it, and it does
not replace trying the real program (`cargo run -p app -- ...`).

1. Run it with the size and the steps to carry out, the last of which names
   the screen, for example:
   `cargo run --release -p render --example screen_preview -- 1600 900 settings_studio`
2. Open `scratch/screen_preview.ppm`. Many viewers do not open `.ppm`; add
   the step `png=LEFT,TOP,WIDTH,HEIGHT` (in pixels, anywhere among the
   steps) and that part of the frame is also written to
   `scratch/screen_preview.png`, e.g. `png=0,0,1600,900` for the whole of a
   1600 × 900 frame.
3. The step names (`menu`, `browser`, `confirm`, `repair`, `settings`,
   `settings_studio`, `new_song_browser`, and the song steps such as
   `mode=3`) are listed in the table row below and in the doc comment at the
   top of `crates/render/examples/screen_preview.rs`. Several steps can be
   given in a row; they run in order.

| Command | What it does | Output |
|---|---|---|
| `cargo run --release -p render --example layout_preview -- [WIDTH HEIGHT] [hidden] [bar=N]` | Draws one frame of the spike on the CPU, without a window or GPU, to check the layout | `scratch/layout_preview.pgm` |
| `cargo run --release -p render --example screen_preview -- [WIDTH HEIGHT] [song=PATH] [STEP ...]` | Draws one frame of the editor on the CPU, in colour, without a window or GPU: `songs_canonical/composer/composer_demo.song` (or the song given) after steps such as `mode=3`, `convert`, `entry=3`, `bars=2`, `library`, `down=2`, `enter`, `right=3`, `tone=1`, `extend=2` (more notes selected), `bar=2` (the selection on bar 2), `meter` (B M, the meter dialog), `addmeter` (its Add meter button), `insert` (a note inserted; in a full bar the bar is held over full), `rest` (R: rest to note, note to rest), `wrap` (the function chooser), `text` (an element's text to edit), `leave` (asks before leaving a held bar), `hide` (H: the selected line hidden), `mute` (M: the selected line's track muted), `itself` (Alt+Home: the line itself selected), `barwidth=-2`, `playing=TICKS`, and the menu and dialogs `empty`, `menu`, `browser`, `browser_many`, `confirm`, `repair`, `repair_edit`, `repair_toss`, `settings`, `settings_rename`, `settings_new`, `settings_delete`, `settings_clef`, `settings_layer`, `settings_studio`, `settings_studio_none`, `settings_studio_typing`, `settings_studio_remove`, `new_song_browser`, `new_song_name`, `new_song_problem`, and F1's `f1=down,right,enter` and `type=TEXT` (listed in its doc comment); `png=LEFT,TOP,WIDTH,HEIGHT` also writes that part of the frame as a PNG. A frame is drawn after each step, as the window does after each key, so the staff's tracks scroll as they would | `scratch/screen_preview.ppm`, `scratch/screen_preview.png` |
| `cargo run --release -p alsa_output --example control_track_test -- [options]` | Test: plays a count-in on the beat pulse, then a reset trigger and an SQ-1 Start on the music's first bar, with Timing Clock on its own port (D-10); optional SQ-1 restarts. Asks you to connect its ports, then waits for Enter. See its `explainer.md` | Terminal |
| `cargo run --release -p song_text --example rhythm_notation_test -- [LIBRARY_FILE] [--play "Name" [--bpm N] [--bars N] [--channel C] [--note N] [--transport]]` | Test: loads `library/Rhythms.library` (or the file given), prints every rhythm in beats and note values, and checks that six kinds of mistake are reported as EFS-6.3 asks. With `--play`, plays that rhythm on the beat-pulse port (Timing Clock on its own port) and asks you to connect the ports first; `--transport` adds Start and Stop, which the FH-2's clock output needs. See its `explainer.md` | Terminal |
| `cargo run -p song_text --example song_notation_test -- [SONG_FILE [STUDIO_FILE]]` | Test: loads `songs/Demo.song` and `songs/Demo.studio` (or the files given), prints the song track by track and bar by bar in beats and note values, checks that the studio gives every track the song needs (a voice track's entry also serves its cue lines), and checks that eight kinds of mistake are reported as EFS-6.3 asks. See its `explainer.md` | Terminal |
| `cargo run --release -p song_text --example song_play_test -- [SONG_FILE [STUDIO_FILE]]` | Test: plays `songs/Demo.song` through `songs/Demo.studio` (or the files given): count-in, beat, chords, bass, the Start cue, with Timing Clock, Start and Stop on the studio's clock port. A note that ends where the next note on its track starts is sent 5 ms short (more with the studio's `retrigger_gap`). Where a sample source changes inside a sounding note, the new notes are sent first and the old ones released after them (legato), so the gate stays high on a mono receiver set to legato. The `_` mark does the same for a note and the next note on its track that starts where it ends; a marked note followed by the same pitch becomes one longer note. Plays through the `sender` crate, the window's own sending loop, and takes commands on one set of open ports: Enter (play from the start), `from N` (from bar N), `loop A B`, `stop`, `quit`; prints the sender's timing report after each play. Opens one output port for each port the studio lists, names them and asks you to connect them first. To hear sample sources (chords and bass notes on their own lines, rhythm below): `-- songs/Sample_source.song songs/Demo.studio`. To hear the Nov 15 notations, one section each (7/8 grouping, chord inversions, repeat signs, `euclid`, the same pitch in two voice layers, the `dynamics` line, `+8va`/`-8va`/`loco`, tempo and meter changes between sections): `-- songs/Nov15_features_1_7.song songs/Nov15_features_1_7.studio`. To hear meter marks on the lead line (4/4 and 5/4 alternating, a bar of 7/8 in 4/4, a mark inside repeat signs, 6/8 with a bar of 9/8): `-- songs_canonical/meter_marks/meter_marks.song songs_canonical/meter_marks/meter_marks.studio`. To hear tempo marks on the lead line (a step, a carried tempo, a ramp that slows 120 to 60 beats/min over two bars, a repeated section that restarts at its own tempo): `-- songs/Tempo_marks/Tempo_marks.song songs/Tempo_marks/Tempo_marks.studio`. A tempo change between sections or at a tempo mark is played with a new anchor at its place; a ramp has one anchor at every clock pulse. Bar numbers in the output continue through meter changes. See its `explainer.md` | Terminal |
| `cargo run -p lilypond_export --example lilypond_export_test -- SONG_FILE [OUTPUT_FILE]` | Test: writes the song as a LilyPond file, to read it as sheet music; then `lilypond -o ~/tmp ~/tmp/NAME.ly` engraves it (LilyPond is installed separately: `sudo apt install lilypond`). Draws plain and dotted values and triplets; anything else is reported with its section, track and bar. See its `explainer.md` | `~/tmp/NAME.ly` (or OUTPUT_FILE), then `~/tmp/NAME.pdf` |
| `cargo run -p song_text --example legato_order_test -- [SONG_FILE [STUDIO_FILE]]` | Test: lists, for `songs/Legato_test.song` and `songs/Demo.studio` (or the files given), every note on and note off the player hands to the ALSA output, track by track, with its instant and channel, and checks that at a sample source change the new note on comes before the old note off. No MIDI hardware needed. To see what ALSA delivers, play the song with `song_play_test` and run `aseqdump -p "Lead Sheet"`. See its `explainer.md` | Terminal |
| `cargo run --release -p alsa_output --example held_notes_test -- [--bpm N] [--bars N] [--channel C] [--first-note N] [--second-note N] [--velocity V]` | Test: the most basic legato case as a keyboard sends it. Each bar the port `Bass` gets a note on at beat 1, a second note on at beat 3 with the first still held, then both note offs at the end of the bar; the port `Beat pulse` gets steady quarter notes. Finds out whether a mono voice keeps one gate and changes pitch at beat 3. Asks you to connect its ports, then waits for Enter. See its `explainer.md` | Terminal |
| `cargo run --release -p alsa_output --example retrigger_gap_test -- [options]` | Test: sends one repeated note on the port `Bass`, in groups of eight eighth notes with a gap before each next note on of 0, 960, 1100, 1250, 1400 and 1600 µs (or `--gaps-us`); `--on-before-off` reverses the order of a touching note off and note on. Finds what a device needs to retrigger its gate. See its `explainer.md` | Terminal |
| `cargo run -p alsa_output --example click [CLIENT:PORT]` | Plays a steady click and prints how far ahead of the ALSA queue's clock each one was stamped. Find CLIENT:PORT with `aconnect -l` | Terminal |
| `cargo run --release -p alsa_output --example delivery_spread -- [--bpm N] [--clock-pulses N] [--load N]` | Measures how late the ALSA queue delivers Timing Clock (F8) clock pulses (D-8) | Terminal |
| `cargo run --release -p alsa_output --example deadline_spread -- [--bpm N] [--clock-pulses N] [--load N] [--spin-us N]` | The same, with the program waiting for each clock pulse itself (D-8 fallback) | Terminal |

More on the measurements: `crates/alsa_output/examples/explainer.md`.

## Tools

| Command | What it does | Output |
|---|---|---|
| `cargo run --release -p atlas_tool` | Rebuilds the glyph atlas from `assets/fonts`. Run after changing the fonts or the glyph list | `assets/atlas/glyphs.pgm`, `assets/atlas/glyphs.txt` |
| `cargo run --release -p atlas_tool --example check_glyphs` | Checks the distance fields of a few glyphs | `scratch/atlas_check/` |
| `python3 tools/migrate_to_composition.py [--at-end] [--default-header] FILE.song ...` | Tool: moves a song written the old way (`repeat n` on sections, a section written again with only `repeat n`) to the `song_composition` block. The block goes before the first section (`--at-end`: at the end, keeping line numbers). Rewrites each file in place, so keep a copy; review the starting key, meter and tempo it picks. A file that already has a `song_composition` is left alone | The files given |
| `python3 tools/add_section_meters.py FILE.song ...` | Tool: writes a `meter` on every section that has none (a section no longer takes the meter of the one before it), copying the meter of the nearest section above, else the song_composition header's. Run it after `migrate_to_composition.py`. Rewrites each file in place, so keep a copy. A section with a `meter_control` line is left alone | The files given |
| `tools/install_desktop.sh [install\|uninstall]` | Tool: makes a double-click on a `.song` file in the file manager open it in the program. Builds the release program (`cargo build --release -p app`), then writes only under `~/.local/share` (no sudo): a launcher `applications/live-lead-sheet.desktop` that starts this project's `tools/open_song.sh`, and a type definition `mime/packages/live-lead-sheet.xml` saying `*.song` is a Live Lead Sheet song, and makes the launcher the default for it. The launcher has no terminal, so a message printed to the terminal is not seen; the window shows what it can (a song that will not read opens the repair view). A code change needs nothing more, since `open_song.sh` builds first; if the project folder moves, run install again. `uninstall` removes both files. Sources: `tools/live-lead-sheet.desktop.in`, `tools/live-lead-sheet-mime.xml` | The two files under `~/.local/share` |
| `tools/open_song.sh [SONG_FILE]` | Tool: what the double-click launcher starts. Builds the release program (`cargo build --release -p app`), then opens the song in it, so a double-click always runs the code as it stands. When nothing changed the build only checks dates and the window opens at once; a build longer than 1 s shows a "Building" window. When the build fails, a window shows the end of cargo's errors and the program is not started, so an older build never stands in for the current code | Build output in `target/open_song_build.log` |
| `./play_here.sh` (in a song folder: copy `play_here.sh` there, or link to it with `ln -s ~/Documents/Live_Lead_Sheet/play_here.sh .`) | Tool: plays the newest `.song` and the newest `.studio` file in the folder it is run from, with `song_play_test` (as the `cargo run --release -p song_text --example song_play_test -- SONG STUDIO` line does), from any folder. Names the file chosen when there was a choice, and says so if the folder has none of either. A copy finds the project at `~/Documents/Live_Lead_Sheet`, or at `LIVE_LEAD_SHEET_DIR` if set | Terminal; stays open for commands (Enter plays, `from N`, `loop A B`, `stop`, `quit`) |
| `./tune_delay.sh [--runs N] [--dry-run] [--set-ms MS] [--port-skipped NAME]` (in a song folder: copy `tune_delay.sh` there, or link to it as for `play_here.sh`) | Tool, specific to Jim's studio: with audio flowing from the NT through the PC to the L-12, measures that path's delay N times (default 5; the measuring code is `~/Documents/LinuxAudioNotes/audio_state_2.py`, or `AUDIO_STATE_FILE`), takes the median in whole milliseconds, and sets `delay_trigger MS ms` in the newest `.studio` file of the folder on every track whose port is not `DistingNT`, except a track with no channel (the clock). `--dry-run` shows the change and writes nothing; `--set-ms` skips the measuring. The logic is `tools/tune_delay.py` | Terminal; the studio file |

## Keeping this file current

When a program, example or control is added, changed or removed, update
this file in the same step.
