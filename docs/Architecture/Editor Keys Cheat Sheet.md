# Live Lead Sheet — Editor Keys

Revision 3 — 5 Dec 2026

`cargo run --release -p app -- [SONG_FILE [STUDIO_FILE]]`

## Every mode

| Task | Keys | Result |
|---|---|---|
| Change mode | F1 to F5 | Arrange Song Sections, Compose Sections, Section Editor, Song Harmony, Track Harmony |
| Song and studio settings | F6 | Opens the settings dialog |
| Menu | F10 | Opens the menu |
| Previous / next section | Ctrl+← / Ctrl+→ | |
| Play from the selected entry; stop | Space | |
| Play from the start | Shift+Space | |
| Loop the selected entry | L | |
| Switch between the music and the library | Tab | |
| Drop a preview, or go back to one selected bar or note | Esc | |
| More / fewer bars across the staff | Ctrl+− / Ctrl+= | |
| Delete the selected entry's section | Shift+Delete | Goes to F1 and asks first |
| Undo / redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | |
| Save / save as | Ctrl+S / Ctrl+Shift+S | |
| Open a song / new song | Ctrl+O / Ctrl+N | |
| Quit | Ctrl+Q | Asks when there are unsaved edits |

## F1 Arrange Song Sections

| Task | Keys | Result |
|---|---|---|
| Move around the rows and cells | ↑ ↓ ← → | |
| **Sections** | | |
| Add a new section | N | Opens the new-section form; adds the section with an entry after the selected row |
| Change a section's name, meter, key, tempo or count-in | S | Opens the section settings form, from any cell |
| Rename a section | Enter on the name | Renames the section and every entry that plays it |
| Delete a section | Shift+Delete | Asks first; deletes the section and every entry that plays it |
| **Entries** | | |
| Add an entry for an existing section | E | Choose the section with ↑ ↓, then Enter |
| Repeat an entry once more | D | Writes the entry again after itself |
| Play an entry more or fewer times | + / − on Plays | At 0 the entry is left out |
| Leave an entry out, or put it back | M | |
| Move a row up or down | Alt+↑ / Alt+↓ | |
| Remove an entry | Delete on the name | The section is kept |
| **Key** | | |
| Key dialog for the selected row | K (or Enter or a click on Key) | On an entry: Entry Key, Section Key, Current Song Key, Song Key from here. On the start or a change line: its key |
| Song key from this entry on | K, ↓ to Song Key from here, choose the key, Enter | Writes the key line just above the entry (adds one if there is none); the entry's own key goes. Not on the first entry: the start's key transposes no entry |
| Entry's own key up / down a semitone | Shift+↑ / Shift+↓ | |
| Entry's own key up / down a fifth | Ctrl+↑ / Ctrl+↓ | |
| Clear an entry's own key, or its use of the section's | Delete on Key | The entry plays the current song key |
| **Meter** | | |
| Choose a meter | Enter on Meter | Opens the meter picker; a section's meter changes only while it holds nothing but rests |
| **Tempo** | | |
| Tempo dialog for the selected row | T (or Enter or a click on Beats/min) | On an entry: Entry Tempo, Section Tempo, Current Song Tempo, Song Tempo from here. On the start or a change line: its tempo |
| Song tempo from this entry on | T, ↓ to Song Tempo from here, type the tempo, Enter | Writes the tempo line just above the entry (the start's tempo on the first entry; adds a line if there is none); the entry's own tempo goes |
| Tempo up or down 1 beat/min | + / − on Tempo | |
| Clear an entry's own tempo, or its use of the section's | Delete on Tempo | The entry plays the current song tempo |

### F1 dialogs

| Dialog | Keys | Result |
|---|---|---|
| Any | Enter / Esc | Accept / cancel |
| Entry's key dialog (K) | ↑ ↓ | Entry Key, Section Key, Current Song Key, Song Key from here (Section Key is skipped when the section has no key of its own) |
| | ← → | Next key round the circle of fifths; on Section or Current Song it moves the choice to Entry Key |
| | M or Space | Major or minor |
| Entry's tempo dialog (T) | ↑ ↓ | Entry Tempo, Section Tempo, Current Song Tempo, Song Tempo from here |
| | Typing, + − | The tempo; on Section or Current Song it moves the choice to Entry Tempo |
| Key picker (start, change line) | ← → | Next key round the circle of fifths |
| | ↑ ↓, M or Space | Major or minor |
| | Delete | No key on this line (change line only) |
| Meter picker | ↑ ↓ or + − | Upper figure |
| | ← → | Lower figure |
| New section and section settings forms | ↑ ↓ or Tab | Next field |
| | ← → on Key | Next key |
| | Delete on Key | No key of its own |
| | ← → and + − on Meter | As in the meter picker |
| Name and tempo fields | Typing, Backspace, Delete, ← → Home End | Edit the text |

## F2 Compose Sections

| Task | Keys | Result |
|---|---|---|
| Select a line | ↑ ↓ | |
| Select a bar | ← → | |
| Widen / narrow the selected bars | Shift+← / Shift+→ | |
| Section key a semitone up / down, notes with it | Shift+↑ / Shift+↓, or K / Shift+K | |
| Section key a fifth up / down, notes with it | Ctrl+↑ / Ctrl+↓, or F / Shift+F | |
| Tempo up / down 5 beats/min | T / Shift+T | |
| A line coupled or sampled | C, then C again | The first press asks |
| Apply the library row to the selected bars | Enter | See "Library" |
| New section from the progression under the library cursor | N | |
| One play fewer / more of the selected entry | [ / ] | |

## F3 Section Editor

| Task | Keys | Result |
|---|---|---|
| **Move** | | |
| Previous / next note | ← / → | Round the section |
| First note of the previous / next bar | Alt+← / Alt+→ | |
| First / last note of the bar | Home / End | |
| First / last note of the section | Ctrl+Home / Ctrl+End | |
| Previous / next line | ↑ / ↓ | |
| **Select** | | |
| Widen / narrow the selection note by note | Shift+← / Shift+→ | |
| Widen / narrow the selection bar by bar | Alt+Shift+← / Alt+Shift+→ | |
| Back to one selected note | Esc | |
| **Enter notes** | | |
| Make a rest a note, or a note a rest | R | Same length; the lead's chord root there, placed by the clef (the chord on a chord track), or the section's tonic, placed the same way, where the lead has no chord |
| Insert a copy of the selected note after it | I or Insert | Pitch, length, marks and tie |
| Insert a copy of the selected note before it | Shift+I | Pitch, length, marks and tie |
| Delete | Delete | The notes after move earlier; a whole function goes. On rests after the last note, the rest of the bar is written again on the beat |
| Delete, then select the note before | Backspace | |
| **Lengths** | | |
| Whole, half, quarter, eighth, sixteenth, thirty-second | 1 2 4 8 6 3 | Keeps the dots |
| Dots: none, one, two, three | . | |
| Half / twice as long | − / = | |
| **Pitch** | | |
| Up / down a semitone | Shift+↑ / Shift+↓ | |
| Up / down a scale step | Ctrl+↑ / Ctrl+↓ | |
| Up / down an octave | Alt+↑ / Alt+↓ | On a chord, writes its octave shift in its brackets, as in vi[+P8] |
| Up / down to the next tone of the lead's chord | Ctrl+Shift+↑ / Ctrl+Shift+↓ | A chord moves every note; on the lead's own chord, its next inversion |
| **Marks** | | |
| Accent, marcato, none | Shift+. ( > ) or A | |
| Softer, still softer, none | Shift+, ( < ) | |
| Staccato on / off | ' | |
| Legato on / off | Shift+− ( _ ) | |
| Fermata on / off | Shift+6 ( ^ ) | |
| Tie to the next note on / off | Shift+` ( ~ ) | |
| Octave sign: +8va, −8va, loco, none | O | A print sign: the notes after it stay as written and sound an octave away; to move a chord itself, use Alt+↑ / ↓ |
| **Functions** | | |
| Wrap the selected notes in a function | Shift+9 ( ( ) | Choose trp, fitQ, fitE, fitH, fitW, fitBar or euclid along the bottom |
| Edit the selected element as text | E | Enter writes it, Esc drops it |
| **Bars** | | |
| Add a bar of rests after the selected bar | Alt+I or Alt+Insert | In every line |
| Add a bar of rests before the selected bar | Alt+Shift+I or Alt+Shift+Insert | In every line |
| Remove the selected bars | Alt+Delete | In every line |
| Write the selected bars again after themselves | Alt+D | In every line |
| Move the selected bars earlier / later | Ctrl+Alt+← / Ctrl+Alt+→ | In every line |
| **Repeats** | | |
| Repeat signs round the selected bars, or off | Shift+5 ( % ) | |
| One play fewer / more of the repeat group | Shift+[ / Shift+] ( { } ) | |
| One play fewer / more of the selected entry | [ / ] | |
| **Copy** | | |
| Copy / cut / paste | Ctrl+C / Ctrl+X / Ctrl+V | Cut removes; paste goes in after the selected note |
| **The line and the section** | | |
| A line coupled or sampled | C, then C again | The first press asks |
| The selected bars of a bass play the lead's chord roots | B | |
| Section key a semitone / a fifth up | K / F | Shift: down |
| Tempo up / down 5 beats/min | T / Shift+T | |
| Section settings form | S | Opens F1's form; F3 comes back when it closes |
| **A bar over full, when leaving it** | | |
| Cut the notes past the bar's end | X | |
| Drop the changes to the bar | D | |
| Keep editing | Esc | |

## F4 Song Harmony

| Task | Keys | Result |
|---|---|---|
| Select an entry | ↑ ↓ | |
| Select a bar | ← → | |
| Widen / narrow the selected bars | Shift+← / Shift+→ | |
| The lead's chords a semitone up / down | Shift+↑ / Shift+↓ | |
| The lead's chords a degree up / down | Ctrl+↑ / Ctrl+↓ | |
| The lead's chords an octave up / down | Alt+↑ / Alt+↓ | |
| Apply the library progression to the selected bars | Enter | |

## F5 Track Harmony

| Task | Keys | Result |
|---|---|---|
| Select a track | ↑ ↓ | |
| Select a bar | ← → | |
| Widen / narrow the selected bars | Shift+← / Shift+→ | |
| The track's harmony a semitone up / down | Shift+↑ / Shift+↓ | |
| The track's harmony a scale step or degree up / down | Ctrl+↑ / Ctrl+↓ | |
| The track's harmony an octave up / down | Alt+↑ / Alt+↓ | |
| Apply the library progression to the selected bars | Enter | |

## Library (after Tab)

| Task | Keys | Result |
|---|---|---|
| Browse | ↑ ↓, or the wheel | Each row shows on the selected bars as a PREVIEW |
| Hear the preview | Space | |
| Apply it | Enter, or a double-click | |
| Drop the preview | Esc | |
| Back to the music | Tab | |

## Song and studio settings (F6)

| Task | Keys | Result |
|---|---|---|
| Choose a row | ↑ ↓ | |
| Edit it | Enter | Type; Enter accepts, Esc cancels |
| Track type / clef / notes (pitched or midi_note) | T / C / P | |
| Make the track the lead | L | |
| Name a voice layer | V | |
| Add a track / delete it | N / Delete | Delete asks first |
| Move a track up / down | Ctrl+↑ / Ctrl+↓ | |
| Between the song and the studio | Tab | |
| Close | Esc | |

## Repair view (a song that does not load)

| Task | Keys | Result |
|---|---|---|
| Move through the mistakes | ↑ ↓, Page Up / Page Down, Home / End | |
| Edit the line | Enter or E | |
| Insert a line after it | I | |
| Toss the line | T or Delete | |
| Toss every line with a mistake | Ctrl+T | |
| Undo | Ctrl+Z | |
| Save | Ctrl+S | |
