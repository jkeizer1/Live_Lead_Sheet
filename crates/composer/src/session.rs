//! The editor's state while the musician composes: the mode they work in,
//! what is selected, where the library browser is, and a preview of what
//! the library row under the cursor would do. Keys and clicks arrive as
//! [`Command`]s; nothing here knows about windows.
//!
//! Browsing is free: moving through a library shows its row applied to the
//! selected bars at once, as a preview that changes nothing until Enter
//! applies it (Esc drops it). The preview is a whole song, so it can also
//! be played before it is applied.

use std::collections::BTreeSet;
use vocabulary::key::Key;
use vocabulary::progression::Progression;
use vocabulary::rhythm_pattern::RhythmPattern;
use vocabulary::song::{CueLineNumber, LineRole, Section, Song, Track, TrackKind};
use vocabulary::time_signature::TimeSignature;

use crate::apply::RhythmBars;
use crate::arrange_editor::{
    ArrangeContext, ArrangeEdit, ArrangeEditor, ArrangeKey, ArrangeRequest, ArrangeTarget,
};
use crate::arrange_writer::write_arrange_edit;
use crate::arrangement::{ArrangeRow, Origin, SectionRow, arrangement_rows};
use crate::composed_bars::BarsAsComposed;
use crate::cue_edit::rhythm_on_cue_line;
use crate::differing_repeat_signs;
use crate::edits::{
    duplicate_entry, move_entry, set_entry_key, set_entry_repeat, set_entry_tempo,
    set_section_tempo,
};
use crate::key_signature::{key_by_fifths, transposed_key};
use crate::library::{Libraries, LibraryRow, LibraryTab};
use crate::message_log::SaidMessage;
use crate::note_edits::{LengthKey, MarkKey};
use crate::section_lines::CueLine;
use crate::session_music::{
    FIRST_LAYER, Step, Target, apply_progression, apply_rhythm, bass_from_roots, cycle_accent,
    is_sampled, make_coupled, make_sampled, move_contents, move_to_chord_tones,
    new_section_from_progression, toggle_rest,
};
use crate::song_document::{SongDocument, read_song};
use crate::song_source::{EntryKeyChoice, SongSource};
use crate::timeline::{EntryView, Timeline};

mod bar_editing;
mod cue_dialog;
#[cfg(test)]
mod cue_dialog_tests;
#[cfg(test)]
mod cue_line_tests;
mod dynamics_dialog;
#[cfg(test)]
mod dynamics_tests;
#[cfg(test)]
mod edit_tests;
mod line_menu;
#[cfg(test)]
mod line_menu_tests;
mod meter_dialog;
#[cfg(test)]
mod meter_tests;
mod note_editing;
mod section_tempo_dialog;
#[cfg(test)]
mod section_tempo_tests;
mod tempo_mark_dialog;
#[cfg(test)]
mod tempo_mark_tests;
mod text_entry;
#[cfg(test)]
mod tie_tests;
#[cfg(test)]
mod triplet_tests;

pub use bar_editing::Clip;
pub use cue_dialog::{
    CueDialog, CueField, CueFocus, CueMessageKind, CuePlacement, CueTarget, DefinitionEdit,
    DefinitionRow, ListButton, NotesFocus, NotesWindow, SYMBOL_GRID_COLUMNS,
};
pub use dynamics_dialog::{
    DynamicsDialog, DynamicsRow, DynamicsTarget, MOST_BARS_OVER, level_choices,
};
pub use line_menu::LineMenu;
pub use meter_dialog::{MeterDialog, MeterRow};
pub use note_editing::HeldLine;
pub use section_tempo_dialog::{SectionTempoDialog, SectionTempoRow};
pub use tempo_mark_dialog::{TempoMarkDialog, TempoMarkRow};
pub use text_entry::{EntryKey, TextEntry};

/// What the musician works on, in the order of the song's hierarchy: the
/// sections in the composition, a section, the lines of a section, then
/// the song's harmony and a track's own harmony. Each mode has its own
/// view and library tab and says where an edit goes. Whether a line is
/// coupled or sampled belongs to the composed line, not to a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The `song_composition` block: the song's start, its key and tempo
    /// changes, and its entries (which section, how many times, in which
    /// key and at which tempo). New sections are made here, not composed.
    ArrangeSongSections,
    /// One section: its key and tempo, its lines' forms.
    ComposeSections,
    /// The Section Editor: the music on a section's lines, note by note
    /// on the staff, and its bars.
    SectionEditor,
    /// The song's harmony: the lead line's chords.
    SongHarmony,
    /// One track's own harmony: a sampled line's source, or a chord
    /// track's chords.
    TrackHarmony,
}

impl Mode {
    pub const ALL: [Mode; 5] = [
        Mode::ArrangeSongSections,
        Mode::ComposeSections,
        Mode::SectionEditor,
        Mode::SongHarmony,
        Mode::TrackHarmony,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Mode::ArrangeSongSections => "Arrange Song Sections",
            Mode::ComposeSections => "Compose Sections",
            Mode::SectionEditor => "Section Editor",
            Mode::SongHarmony => "Song Harmony",
            Mode::TrackHarmony => "Track Harmony",
        }
    }

    /// The function key that picks it.
    #[must_use]
    pub const fn key_name(self) -> &'static str {
        match self {
            Mode::ArrangeSongSections => "F1",
            Mode::ComposeSections => "F2",
            Mode::SectionEditor => "F3",
            Mode::SongHarmony => "F4",
            Mode::TrackHarmony => "F5",
        }
    }

    /// The view the mode renders.
    #[must_use]
    pub const fn view(self) -> Zoom {
        match self {
            Mode::ArrangeSongSections => Zoom::Form,
            Mode::ComposeSections => Zoom::Tracks,
            Mode::SectionEditor | Mode::TrackHarmony => Zoom::Staff,
            Mode::SongHarmony => Zoom::Harmony,
        }
    }

    const fn tab(self) -> LibraryTab {
        match self {
            Mode::SectionEditor => LibraryTab::Rhythms,
            Mode::ArrangeSongSections
            | Mode::ComposeSections
            | Mode::SongHarmony
            | Mode::TrackHarmony => LibraryTab::Progressions,
        }
    }
}

/// The view a mode renders, from the whole form down to the staff a
/// musician reads to play along. Chosen by the mode, never on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zoom {
    Form,
    Harmony,
    Tracks,
    Staff,
}

/// Where the arrow keys act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Main,
    Library,
}

/// What is selected: an entry of the composition, a range of its bars, a
/// voice track, and (on the staff) one element of that track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub entry: usize,
    pub first_bar: usize,
    pub last_bar: usize,
    pub track: usize,
    /// The element's place among the track's elements in the section: the
    /// first selected, in the Section Editor.
    pub element: usize,
    /// The last selected element, the same as `element` when one is
    /// selected (Shift+Left and Shift+Right in the Section Editor).
    pub last_element: usize,
    /// Which time through a repeated entry the staff shows the selection
    /// in, 1 the first. The bars are the section's, the same each time, so
    /// an edit changes every time through; this only says where to look.
    pub pass_number: u32,
    /// Which line of the section editor is selected: the voice track's
    /// notes, or a cue line.
    pub line: SelectedLine,
    /// The selected line itself is selected, not a note (Alt+Home, or a
    /// click on its name): Alt+↑ or Alt+↓ move it; ← or → return to the
    /// notes (EFS-5.14). On a notes line this selects the track.
    pub line_itself: bool,
    /// F2: the block's other end, when it spans several lines, above or
    /// below `track` (Ctrl+Shift+↑ or ↓, Alt+End). `None`: `track` alone.
    /// Any other selection of a bar or line sets it back to `None`.
    pub last_track: Option<usize>,
    /// The bar the bar range was started from (F2, F4, F5): Shift+← or →
    /// move the range's other end, so the range widens left or right of it
    /// and narrows back towards it. When it is neither end of the range
    /// (the range was set another way), the range's first bar counts.
    pub anchor_bar: usize,
    /// The entry a range of entries was started from (Shift+click on the
    /// form strip, Shift+PageUp or Shift+PageDown), when several are selected:
    /// the range runs from it to `entry`, which the editors show. L loops
    /// the range and Space plays from its first entry. `None`: `entry`
    /// alone. Selecting another entry any other way, or Esc, sets it back
    /// to `None`.
    pub entry_range_anchor: Option<usize>,
}

/// Which of a voice track's lines, as the screen draws them one under
/// another: its notes, its dynamics line, or one of its cue lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackLine {
    Notes,
    Dynamics,
    /// The cue line's number, from 1.
    Cue(u8),
}

/// A line of the Section Editor hidden with H (EFS-1.5). Not composed:
/// never written to the song.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HiddenLine {
    pub track_name: String,
    pub line: TrackLine,
}

/// A line of the section editor that ↑ and ↓ select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectedLine {
    /// The selected voice track's notes.
    Notes,
    /// The selected voice track's dynamics line in the section.
    Dynamics,
    /// The section's cue line, by its place among them
    /// (`section_lines::cue_lines`).
    Cue(usize),
}

impl Selection {
    #[must_use]
    pub fn bar_count(&self) -> usize {
        self.last_bar - self.first_bar + 1
    }

    #[must_use]
    pub fn contains_bar(&self, entry: usize, bar: usize) -> bool {
        entry == self.entry && (self.first_bar..=self.last_bar).contains(&bar)
    }

    /// The selected entries, from the earlier of `entry` and
    /// `entry_range_anchor` to the later.
    #[must_use]
    pub fn entries(&self) -> std::ops::RangeInclusive<usize> {
        let anchor: usize = self.entry_range_anchor.unwrap_or(self.entry);
        self.entry.min(anchor)..=self.entry.max(anchor)
    }

    /// The selected tracks, from the upper of `track` and `last_track` to
    /// the lower.
    #[must_use]
    pub fn tracks(&self) -> std::ops::RangeInclusive<usize> {
        let end: usize = self.last_track.unwrap_or(self.track);
        self.track.min(end)..=self.track.max(end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    Done,
    Problem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub kind: MessageKind,
    pub text: String,
    /// Counts the messages said so far, so the program can tell a new
    /// message from the same one still showing (to log each one once).
    pub number: u64,
}

/// A library row applied as a preview, not yet in the song.
pub struct Preview {
    pub label: String,
    pub text: String,
    pub song: Song,
    /// The previewed song as the editors show it (see `Session::timeline`).
    pub timeline: Timeline,
    /// The previewed song's whole composition, for the form strip and Play.
    pub composition: Timeline,
}

/// What a key or click asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    SetMode(Mode),
    /// The staff's bars wider (fewer across) or narrower (more across), by
    /// steps of a quarter.
    StaffBarWidth(i8),
    /// The previous (-1) or next (1) section of the composition: Ctrl+Left
    /// and Ctrl+Right, and in the Section Editor S then Left or Right (there
    /// Ctrl+Left and Ctrl+Right step bars). While a section is shown as composed,
    /// the previous or next section of F1's sections list, as composed.
    StepSection(i8),
    /// The selected section as composed: the `Section Key:` line of F3.
    ShowSectionAsComposed,
    /// An entry of the composition, as it plays: a click on the form strip
    /// or on a `Transposition:` line of F3. It leaves the section shown as
    /// composed. (`SelectEntry` is an entry of what the editors show.)
    SelectCompositionEntry(usize),
    /// Between the main view and the library browser.
    SwitchPane,
    SetTab(LibraryTab),
    NextTab,
    Left,
    Right,
    Up,
    Down,
    /// Grow or shrink the selection (Shift+arrows): note by note in the
    /// Section Editor, bar by bar elsewhere.
    ExtendLeft,
    ExtendRight,
    /// Grow or shrink the selection bar by bar in the Section Editor
    /// (Ctrl+Shift+Left/Right).
    ExtendBars(i8),
    /// The first note of the previous (-1) or next (1) bar, round the
    /// section (Ctrl+Left and Ctrl+Right in the Section Editor).
    StepBar(i8),
    /// The first or last note of the bar, or of the section (Ctrl+Home,
    /// Ctrl+End).
    NoteEdge {
        end: bool,
        section: bool,
    },
    /// The top track or the bottom one (Home, End in the Section Editor),
    /// in the selected bar; the view scrolls to show it.
    TrackEdge {
        end: bool,
    },
    /// The selected notes' length (1 2 4 8 6 3, `.`, `-`, `=`).
    Length(LengthKey),
    /// A copy of the selected note after it (`"` Right) or before it
    /// (`"` Left). On a bar's last note the copy after it goes at the start
    /// of the next bar; on a bar's first note the copy before it goes at
    /// the end of the bar before.
    InsertNote {
        before: bool,
    },
    /// The selected notes removed (D, or Backspace, which then selects the
    /// note before).
    DeleteNotes {
        backspace: bool,
    },
    /// A mark on the selected notes (`>` `<` `'` `_` `^` `~`).
    Mark(MarkKey),
    /// The octave annotation at the selected note: none, +8va, -8va, loco
    /// (O).
    OctaveAnnotation,
    /// A bar of rests in every line of the section (B I, then a key).
    InsertBar(BarInsertPlace),
    /// The selected bars removed from every line of the section (B D).
    DeleteBars,
    /// The selected bars written again after themselves (B `"`).
    DuplicateBars,
    /// The selected bars one bar earlier (-1) or later (1) (B Left/Right).
    MoveBars(i8),
    /// Ctrl+C, Ctrl+X, Ctrl+V.
    CopyNotes,
    CutNotes,
    PasteNotes,
    /// Wrap the selected notes in a function, chosen along the bottom of
    /// the screen (`(`).
    WrapFunction,
    /// Edit the selected element as text (E).
    EditAsText,
    /// Repeat signs round the selected bars, or off them (B %).
    RepeatSigns,
    /// One play fewer (-1) or more (1) of the repeat group the selection is
    /// in (B -, B +).
    RepeatGroupPlays(i8),
    /// The selected bars of the selected line written `%`: each plays the
    /// bar before it again (B /).
    BarAgain,
    /// The tempo mark dialog for the selected bar (B T).
    OpenTempoMark,
    /// The section tempo dialog for the selected section (T in F3).
    OpenSectionTempo,
    /// The dynamics dialog for the selected bar of the selected track
    /// (B Y).
    OpenDynamics,
    /// A click on a choice or button of the dynamics dialog.
    DynamicsClick(DynamicsTarget),
    /// The meter dialog for the selected bar (B M).
    OpenMeter,
    /// A click on a button of the meter dialog.
    MeterClick(MeterRow),
    /// A click on a menu row, choice, check box or button of the cue
    /// dialog.
    CueClick(CueTarget),
    /// The menu of lines the section can take (Ins in F3).
    OpenLineMenu,
    /// The selected line removed from the section, asking first (Delete in
    /// F3).
    DeleteLine,
    /// The answer to "bar 3 is over full" when leaving it: cut the notes
    /// past its end (X), or undo the changes to the bar (U).
    HeldCut,
    HeldUndo,
    /// An editing key in the field at the bottom of the screen.
    EntryKey(EntryKey),
    /// Apply the preview to the song (Enter).
    Commit,
    /// Drop the preview, or the bar range (Esc).
    Cancel,
    /// Move what is selected by an interval.
    Move(Step),
    /// The selected notes by tones of the lead's chord, up or down.
    ChordTone(i16),
    /// The selected section's key (or, in the form view, the entry's) by
    /// semitones, written notes moving with it.
    KeyBySemitones(i16),
    /// The same, round the circle of fifths.
    KeyByFifths(i16),
    /// O in F2: Section Only on or off.
    ToggleSectionOnly,
    /// Ctrl+Shift+↓ or ↑ in F2: the block one line longer or shorter.
    ExtendLines(isize),
    /// Alt+Home in F2: the selected line across every bar.
    SelectRow,
    /// Alt+End in F2: the selected bars on every line.
    SelectColumn,
    /// Ctrl+R in F2: the song back as it was when F2 was opened.
    RestoreCompose,
    /// Shift+PageUp or Shift+PageDown: the range of entries one entry wider or
    /// narrower, at the end that is not where it started.
    ExtendEntries(isize),
    /// Shift+click on the form strip: the entries from the one the range
    /// started from to entry `to`.
    ExtendEntriesTo(usize),
    /// L: the selected entries added to the loop, or removed from it when
    /// every one of them is in it already.
    ToggleLoopEntries,
    /// Shift+L: the whole loop removed.
    ClearLoop,
    /// Tempo by beats per minute.
    Tempo(i16),
    Repeat(i16),
    /// The selected line's track muted for playback, or playing again (M in
    /// the Section Editor), at once, also while playing. Not written to the
    /// song.
    ToggleLineMute,
    /// H in the Section Editor: the selected line hidden, or shown again
    /// (EFS-1.5). Not written to the song.
    ToggleLineHidden,
    /// Alt+Home in the Section Editor: the selected line itself selected,
    /// not a note (EFS-5.14).
    SelectLineItself,
    /// A click on a line's name in the Section Editor: line `line` of voice
    /// track `track` itself selected (EFS-5.14).
    SelectLine {
        track: usize,
        line: SelectedLine,
    },
    /// `*` in the Section Editor (`Cue_Spec.md`, section 6): the Cue Apply
    /// Dialog on a cue line; on a voice track's note, its first cue line at
    /// the note, or the dialog when the track has no cue line.
    ApplyCue,
    /// A click on an element of a cue line in the Section Editor: the cue
    /// line at `place` among the section's cue lines selected, and its
    /// element `element` in bar `bar` of entry `entry`.
    SelectCueElement {
        entry: usize,
        bar: usize,
        track: usize,
        place: usize,
        element: usize,
    },
    MoveEntry(i16),
    /// The selected entry composed again after itself (`"`).
    DuplicateEntry,
    /// Shift+Delete in any mode: F1, on the selected entry, asking whether
    /// to delete its section and every entry that plays it.
    AskDeleteSection,
    /// S then Enter in the Section Editor (F3): F1's section settings form for the
    /// selected entry's section; F3 again when the form closes.
    AskSectionSettings,
    /// K in the Section Editor: the same form with its key grid open, to
    /// choose the section's key; F3 again when the form closes.
    AskSectionKey,
    CycleAccent,
    /// The selected rest becomes a note (or a note a rest), same length.
    ToggleRest,
    /// The selected track's line in the section changes between coupled
    /// and sampled. The first press asks; the second converts.
    ConvertLineForm,
    /// The selected bars of a mono voice play the roots of the lead's
    /// chords (B R in the Section Editor).
    BassFromRoots,
    NewSectionFromProgression,
    Undo,
    Redo,
    SelectEntry(usize),
    SelectBar {
        entry: usize,
        bar: usize,
    },
    SelectTrack(usize),
    SelectElement {
        entry: usize,
        bar: usize,
        track: usize,
        element: usize,
        pass_number: u32,
    },
    SelectLibraryRow(usize),
    /// B, S or `"` in the Section Editor (or I after B): the next key acts
    /// on the bars, the section or the selected note.
    StartOperator(Operator),
    /// The waiting letter ended: by Esc, or by a key it does not take, which
    /// is then not acted on.
    EndOperator {
        escape: bool,
    },
    /// A key in F1 (Arrange Song Sections).
    Arrange(ArrangeKey),
    /// A click in F1.
    ArrangeClick {
        target: ArrangeTarget,
        double: bool,
    },
}

pub struct Session {
    document: SongDocument,
    libraries: Libraries,
    /// What F2, F3 and F4 show and move through: the composition, or, while
    /// a section is shown as composed, that section alone.
    timeline: Timeline,
    /// The whole composition, every entry with its modifiers: what F1, the
    /// form strip and Play use, whichever view the editors show.
    composition: Timeline,
    /// The section shown as composed, when one is: chosen in F1's sections
    /// list or by the `Section Key:` line of F3. `None` shows the selected
    /// entry, as it plays.
    composed_section: Option<String>,
    /// F2's Section Only mode (O): the key keys move the section's own key
    /// and its notes whatever the entry plays, and no entry is changed.
    /// Off, F2 moves the key the selected entry plays. Not written to the
    /// song.
    section_only: bool,
    /// The song text as it was when F2 was last opened from another mode,
    /// for Ctrl+R there. It does not depend on how far undo reaches.
    compose_snapshot: Option<String>,
    /// The entries marked as the loop with L: one run of neighbouring
    /// entries of the composition, apart from the selection, so the
    /// musician can edit one entry while the loop plays others too. Space
    /// plays it round and round. Not written to the song.
    loop_entries: Option<std::ops::RangeInclusive<usize>>,
    /// Follow (F): while the song or a loop plays, the selected entry, and
    /// so the editors, move with the entry playing. Off, the editors stay
    /// on the entry the musician selected. Not written to the song.
    follow: bool,
    preview: Option<Preview>,
    pub mode: Mode,
    pub zoom: Zoom,
    pub pane: Pane,
    pub tab: LibraryTab,
    pub selection: Selection,
    /// How much wider (positive) or narrower than the screen's own choice
    /// the staff draws its bars, in steps of ×1.25.
    pub staff_bar_width_steps: i8,
    /// The staff view's first track in view, when not every track fits
    /// (index in the timeline's tracks). The tracks, the lead among them,
    /// scroll one at a time as the selection leaves the view. The staff
    /// view settles it each frame (it alone knows the tracks' heights) and
    /// the window writes it back here.
    pub staff_first_scrolled_track: usize,
    /// The tracks muted with M in the Section Editor, by name: a playback
    /// control for this session only, never written to the song file, so a
    /// song opens with nothing muted.
    muted_tracks: BTreeSet<String>,
    /// The lines hidden with H in the Section Editor (EFS-1.5): a screen
    /// control for this session only, never written to the song file, so a
    /// song opens with every line shown.
    hidden_lines: BTreeSet<HiddenLine>,
    /// The row under the cursor in each library: progressions, rhythms.
    cursors: [usize; 2],
    message: Option<Message>,
    messages_said_count: u64,
    /// Everything said since the app last took it, for the message log.
    said: Vec<SaidMessage>,
    /// The Section Editor's note on bars written out, as last handed to
    /// the message log, so it is logged once each time it appears.
    written_out_noted: Option<String>,
    /// The section and track whose line form change was asked about, so
    /// the next press converts it; any other command forgets it.
    form_change_asked: Option<(String, String)>,
    /// The mode Shift+Delete was pressed in, when it was not F1: the delete
    /// question is asked in F1, and cancelling it goes back there.
    mode_before_question: Option<Mode>,
    /// The mode the section settings form was opened from (S in F3): it
    /// comes back there when the form closes, written or cancelled.
    mode_before_settings: Option<Mode>,
    /// F1's selected row and cell, and its open dialog.
    arrange: ArrangeEditor,
    /// The selected line held in the editor while a bar is over full.
    held: Option<HeldLine>,
    /// What leaving the held bar waits for, while it is asked about.
    leave: Option<note_editing::Leave>,
    /// The notes or bars copied last.
    clip: Option<note_editing::Clip>,
    /// Song text for the system clipboard, for the app to take.
    clipboard_text: Option<String>,
    /// A save asked for while a bar was held, to be done once it is not.
    save_requested: bool,
    /// The function chooser or the text of an element being edited, at the
    /// bottom of the screen.
    entry: Option<note_editing::TextEntry>,
    /// The key pressed (B, S, `"`, B I) that waits for the key saying what
    /// to do.
    operator: Option<Operator>,
    /// The bars B I has added since it was pressed, so the other arrow can
    /// take them back one by one.
    bar_insert_run: Option<bar_editing::BarInsertRun>,
    /// The tempo mark dialog (B T), while it is open.
    tempo_mark: Option<TempoMarkDialog>,
    /// The section tempo dialog (T in F3), while it is open.
    section_tempo: Option<SectionTempoDialog>,
    /// The dynamics dialog (B Y), while it is open.
    dynamics: Option<DynamicsDialog>,
    /// The meter dialog (B M), while it is open.
    meter: Option<MeterDialog>,
    /// The menu of lines Ins can add, while it is open.
    line_menu: Option<LineMenu>,
    /// The line Shift+Delete asked about, so the next press removes it; any
    /// other command forgets it.
    line_delete_asked: Option<CueLine>,
    /// The cue dialog (Enter on a cue line's bar), while it is open.
    cue_dialog: Option<CueDialog>,
}

/// A key in the Section Editor that names what the next key acts on, as
/// Blender's operators do: B the selected bars, S the section, `"` a copy
/// of the selected note. The next key says what to do by its own name (D
/// deletes, I inserts, an arrow says which way).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Bars,
    Section,
    /// I after B: a bar of rests, placed by the next key.
    InsertBar,
    /// A bar inserted at a repeat's first bar (before it) or last bar
    /// (`after`): % puts it inside the repeat, Enter outside.
    RepeatEdge {
        after: bool,
    },
    /// `"`: a copy of the selected note, before or after it by the arrow.
    CopyNote,
}

impl Operator {
    /// The keys that start it, as a message names them.
    #[must_use]
    pub fn keys(self) -> &'static str {
        match self {
            Operator::Bars => "B",
            Operator::Section => "S",
            Operator::InsertBar | Operator::RepeatEdge { .. } => "B I",
            Operator::CopyNote => "\"",
        }
    }

    /// The keys that may follow, as the screen lists them while it waits.
    #[must_use]
    pub fn keys_text(self) -> &'static str {
        match self {
            Operator::Bars => {
                "B:   <- -> move   I insert   D delete   \" duplicate   % repeat   + - plays   / bar again   R roots   T tempo   Y dynamics   M meter   Esc cancel"
            }
            Operator::Section => "S:   <- -> section   E edit settings   Esc or Enter cancel",
            Operator::InsertBar => "B I:   <- before   -> after   Home start   End end   Esc done",
            Operator::RepeatEdge { .. } => "Repeat edge:   % inside   Enter outside   Esc cancel",
            Operator::CopyNote => "\":   <- before   -> after   Esc cancel",
        }
    }
}

/// Where B I puts a bar of rests (Editor Keys Cheat Sheet, "Bars").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarInsertPlace {
    /// Before the selected bars (B I Left) or after them (B I Right). Next
    /// to a bar inside repeat signs the new bar is inside them too; at a
    /// repeat's first or last bar it asks first.
    Beside { after: bool },
    /// The answer at a repeat's first or last bar: inside the repeat (%)
    /// or outside it (Enter).
    AtRepeatEdge { after: bool, inside: bool },
    /// Before the section's first bar (B I Home) or after its last (B I
    /// End): a plain bar, outside any repeat.
    SectionEdge { end: bool },
}

/// Bars from about half (1.25^-3 ≈ 0.51) to 2.4 times (1.25^4 ≈ 2.44)
/// their usual width. Narrower than half, eighth notes crowd together.
/// What Tab, or a click on the library, says in F2.
const NO_LIBRARY_IN_F2: &str = "F2 has no library. Rhythms are in F3, progressions in F4 and F5.";

const STAFF_BAR_NARROWEST_STEPS: i8 = -3;
const STAFF_BAR_WIDEST_STEPS: i8 = 4;

const fn tab_index(tab: LibraryTab) -> usize {
    match tab {
        LibraryTab::Progressions => 0,
        LibraryTab::Rhythms => 1,
    }
}

impl Session {
    #[must_use]
    pub fn new(document: SongDocument, libraries: Libraries) -> Session {
        let timeline: Timeline =
            Timeline::build(document.song(), document.source(), document.text());
        // Start on the first entry that is not the count-in: that is where
        // the music is.
        let entry: usize = timeline
            .entries
            .iter()
            .position(|entry: &EntryView| !entry.count_in && !entry.muted)
            .unwrap_or(0);
        let mut session: Session = Session {
            document,
            libraries,
            composition: timeline.clone(),
            timeline,
            composed_section: None,
            // F2 opens moving the key the entry plays.
            section_only: false,
            // Taken when F2 opens.
            compose_snapshot: None,
            // A song opens with no loop.
            loop_entries: None,
            // Off: the edit focus stays where the musician puts it.
            follow: false,
            preview: None,
            // The program opens on F1, the song's composition.
            mode: Mode::ArrangeSongSections,
            zoom: Mode::ArrangeSongSections.view(),
            pane: Pane::Main,
            tab: Mode::ArrangeSongSections.tab(),
            selection: Selection {
                entry,
                first_bar: 0,
                last_bar: 0,
                track: 0,
                element: 0,
                last_element: 0,
                pass_number: 1,
                line: SelectedLine::Notes,
                line_itself: false,
                last_track: None,
                anchor_bar: 0,
                entry_range_anchor: None,
            },
            cursors: [0, 0],
            staff_bar_width_steps: 0,
            // Scrolled to the top: the first tracks in the song's order.
            staff_first_scrolled_track: 0,
            muted_tracks: BTreeSet::new(),
            hidden_lines: BTreeSet::new(),
            message: None,
            messages_said_count: 0,
            said: Vec::new(),
            written_out_noted: None,
            form_change_asked: None,
            mode_before_question: None,
            mode_before_settings: None,
            arrange: ArrangeEditor::default(),
            held: None,
            leave: None,
            clip: None,
            clipboard_text: None,
            save_requested: false,
            entry: None,
            operator: None,
            bar_insert_run: None,
            tempo_mark: None,
            section_tempo: None,
            dynamics: None,
            meter: None,
            line_menu: None,
            cue_dialog: None,
            line_delete_asked: None,
        };
        session.cursors[0] = session.first_item_row(LibraryTab::Progressions);
        session.cursors[1] = session.first_item_row(LibraryTab::Rhythms);
        session.arrange_select_entry_row();
        session
    }

    #[must_use]
    pub fn document(&self) -> &SongDocument {
        &self.document
    }

    #[must_use]
    pub fn libraries(&self) -> &Libraries {
        &self.libraries
    }

    /// What F2, F3 and F4 show: the composition, or the section shown as
    /// composed; the preview when there is one.
    #[must_use]
    pub fn timeline(&self) -> &Timeline {
        self.preview
            .as_ref()
            .map_or(&self.timeline, |preview: &Preview| &preview.timeline)
    }

    /// The whole composition, for F1, the form strip and Play, whichever
    /// view the editors show; the preview's when there is one.
    #[must_use]
    pub fn composition(&self) -> &Timeline {
        self.preview
            .as_ref()
            .map_or(&self.composition, |preview: &Preview| &preview.composition)
    }

    /// The section shown as composed, if the editors show one; else they
    /// show the selected entry as it plays.
    #[must_use]
    pub fn composed_section(&self) -> Option<&str> {
        self.composed_section.as_deref()
    }

    /// What the editors show of `song`, read from the song `text`: the
    /// composition, or the section shown as composed. When that section is
    /// gone (renamed or deleted), the composition.
    fn shown_timeline_of(
        &self,
        song: &Song,
        source: &SongSource,
        text: &str,
        composition: &Timeline,
    ) -> Timeline {
        self.composed_section
            .as_deref()
            .and_then(|name: &str| Timeline::build_composed(song, source, text, name))
            .unwrap_or_else(|| composition.clone())
    }

    /// Shows section `name` as composed in F2, F3 and F4: its own key, its
    /// notes as written; an edit there is written into it as it is.
    fn show_composed(&mut self, name: &str) {
        if self.composed_section.as_deref() == Some(name) {
            return;
        }
        self.drop_preview();
        self.composed_section = Some(name.to_string());
        self.rebuild_timeline();
        self.select(0, 0, None, None);
    }

    /// The composition entry Play starts from: the selected entry; while a
    /// section is shown as composed, the first entry that plays it, which
    /// the editors then show as it plays. Played `from_start`, the song's
    /// first entry, so the editors follow the composition as it plays.
    ///
    /// # Errors
    ///
    /// When no entry plays the section shown as composed, with a message
    /// saying what to do.
    pub fn entry_to_play(&mut self, from_start: bool) -> Result<usize, String> {
        let Some(name) = self.composed_section.clone() else {
            return Ok(self.selection.entry);
        };
        if from_start {
            self.show_entry(0);
            return Ok(0);
        }
        let entry: usize = self
            .composition
            .entries
            .iter()
            .position(|entry: &EntryView| entry.section_name == name && !entry.muted)
            .ok_or_else(|| String::from("Add the section to an entry to play"))?;
        self.show_entry(entry);
        Ok(entry)
    }

    /// Shows composition entry `entry` as it plays, leaving the section
    /// shown as composed.
    fn show_entry(&mut self, entry: usize) {
        if self.composed_section.take().is_some() {
            self.drop_preview();
            self.rebuild_timeline();
        }
        self.select(entry, 0, None, None);
    }

    /// Shift+PageUp or Shift+PageDown: the range's moving end, the entry
    /// the editors show, one entry earlier or later.
    fn extend_entries(&mut self, delta: isize) {
        if let Some(to) = self.selection.entry.checked_add_signed(delta) {
            self.extend_entries_to(to);
        }
    }

    /// The entries from the one the range started from to entry `to`,
    /// which the editors then show. From a section shown as composed, no
    /// entry was selected, so the range starts at `to`.
    fn extend_entries_to(&mut self, to: usize) {
        if to >= self.composition.entries.len() {
            return;
        }
        if self.composed_section.is_some() {
            self.show_entry(to);
            return;
        }
        let anchor: usize = self
            .selection
            .entry_range_anchor
            .unwrap_or(self.selection.entry);
        self.select(to, 0, None, None);
        self.selection.entry_range_anchor = (anchor != to).then_some(anchor);
    }

    /// The selected entries of the composition, from the first to the
    /// last: what L adds to the loop or removes from it. One entry unless a
    /// range was selected.
    #[must_use]
    pub fn entry_range(&self) -> std::ops::RangeInclusive<usize> {
        self.selection.entries()
    }

    /// The entries marked as the loop, when there is one: what Space
    /// plays round and round. None once an edit in F1 leaves the marked
    /// entries past the composition's end.
    #[must_use]
    pub fn loop_entries(&self) -> Option<std::ops::RangeInclusive<usize>> {
        self.loop_entries
            .clone()
            .filter(|entries| *entries.end() < self.composition.entries.len())
    }

    /// Whether Follow is on: the editors move with the entry playing.
    #[must_use]
    pub fn follow(&self) -> bool {
        self.follow
    }

    /// F: Follow on or off, in every mode.
    pub fn toggle_follow(&mut self) {
        self.follow = !self.follow;
        let text: &str = if self.follow {
            "Follow on: while playing, the editors move with the entry playing."
        } else {
            "Follow off: the editors stay on the selected entry."
        };
        self.say(MessageKind::Done, text.to_string());
    }

    /// While playing with Follow on: entry `entry` of the composition is
    /// playing, so it becomes the selected entry, which the editors show
    /// and edits go to. A section shown as composed is left as it is, and
    /// so is a selection of several entries (Shift+PageUp, Shift+PageDown
    /// or Shift+click), so it can be looped while playing; Follow goes on
    /// once the selection is one entry again.
    pub fn follow_playing_entry(&mut self, entry: usize) {
        if self.follow
            && self.composed_section.is_none()
            && self.selection.entry_range_anchor.is_none()
            && entry != self.selection.entry
            && entry < self.composition.entries.len()
        {
            self.select(entry, 0, None, None);
        }
    }

    /// L and Shift+L.
    fn loop_command(&mut self, command: Command) {
        match command {
            Command::ToggleLoopEntries => self.toggle_loop_entries(),
            Command::ClearLoop => self.clear_loop(),
            _ => {}
        }
    }

    /// Shift+L: the whole loop removed, whatever is selected.
    fn clear_loop(&mut self) {
        let text: &str = if self.loop_entries.take().is_some() {
            "Loop removed. Space plays from the selected entry."
        } else {
            "There is no loop to remove."
        };
        self.say(MessageKind::Done, text.to_string());
    }

    /// L: the selected entries added to the loop, which stays one run of
    /// neighbouring entries (adding entry 8 to a loop of 4 to 6 makes it 4
    /// to 8). When every selected entry is in the loop already, they are
    /// removed instead, from the loop's start or end only, so the loop
    /// stays one run.
    fn toggle_loop_entries(&mut self) {
        if self.composed_section.is_some() {
            self.say(
                MessageKind::Problem,
                String::from("A section shown as composed has no entry to loop. Click an entry on the form strip."),
            );
            return;
        }
        let selected: std::ops::RangeInclusive<usize> = self.selection.entries();
        let (first, last): (usize, usize) = (*selected.start(), *selected.end());
        let new_loop: Option<std::ops::RangeInclusive<usize>> = match self.loop_entries() {
            None => Some(selected),
            Some(marked) if marked.contains(&first) && marked.contains(&last) => {
                if marked == selected {
                    None
                } else if first == *marked.start() {
                    Some(last + 1..=*marked.end())
                } else if last == *marked.end() {
                    Some(*marked.start()..=first - 1)
                } else {
                    self.say(
                        MessageKind::Problem,
                        String::from("The loop is one run of entries. Remove entries from its first or last entry."),
                    );
                    return;
                }
            }
            Some(marked) => Some(first.min(*marked.start())..=last.max(*marked.end())),
        };
        let text: String = match &new_loop {
            None => String::from("Loop removed. Space plays from the selected entry."),
            Some(entries) if entries.start() == entries.end() => {
                format!("Loop: entry {}. Space plays it.", entries.start() + 1)
            }
            Some(entries) => format!(
                "Loop: entries {} to {}. Space plays them.",
                entries.start() + 1,
                entries.end() + 1
            ),
        };
        self.loop_entries = new_loop;
        self.say(MessageKind::Done, text);
    }

    /// What Play plays: the preview when there is one, so a library row
    /// can be heard before it is kept.
    #[must_use]
    pub fn playing_song(&self) -> &Song {
        self.preview
            .as_ref()
            .map_or(self.document.song(), |preview: &Preview| &preview.song)
    }

    #[must_use]
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    #[must_use]
    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }

    pub fn say(&mut self, kind: MessageKind, text: String) {
        self.say_with_hints(kind, text, Vec::new());
    }

    /// Says `text` on screen; `hints` go only to the message list (Ctrl+?),
    /// for detail the musician does not need mid-session.
    pub fn say_with_hints(&mut self, kind: MessageKind, text: String, hints: Vec<String>) {
        self.messages_said_count += 1;
        let mut said: SaidMessage = SaidMessage::new(kind, text.clone());
        said.hints = hints;
        self.said.push(said);
        self.message = Some(Message {
            kind,
            text,
            number: self.messages_said_count,
        });
    }

    /// Everything said since the last call, for the message log, oldest
    /// first. The Section Editor's note on differing repeat signs is drawn
    /// on the staff, not said; it is handed on here the first time it shows.
    pub fn take_said(&mut self) -> Vec<SaidMessage> {
        let note: Option<SaidMessage> = if self.mode == Mode::SectionEditor {
            self.timeline()
                .entries
                .get(self.selection.entry)
                .and_then(|entry: &EntryView| entry.bars_as_composed.repeat_signs_note())
        } else {
            None
        };
        let note_text: Option<String> = note.as_ref().map(|note: &SaidMessage| note.text.clone());
        if note_text != self.written_out_noted {
            self.written_out_noted = note_text;
            self.said.extend(note);
        }
        std::mem::take(&mut self.said)
    }

    /// Says which sections have lines whose repeat signs differ, when the
    /// song has any: called when a song opens.
    pub fn say_if_repeat_signs_differ(&mut self) {
        if let Some(message) = differing_repeat_signs::opening_message(&self.composition) {
            self.messages_said_count += 1;
            self.message = Some(Message {
                kind: message.kind,
                text: message.text.clone(),
                number: self.messages_said_count,
            });
            self.said.push(message);
        }
    }

    /// Why Play does nothing, while a section's lines' repeat signs differ.
    #[must_use]
    pub fn play_refusal(&self) -> Option<String> {
        differing_repeat_signs::play_refusal(&self.composition)
    }

    /// The Section Editor shows a section whose lines' repeat signs differ.
    fn repeat_signs_differ_here(&self) -> bool {
        self.mode == Mode::SectionEditor
            && self
                .timeline()
                .entries
                .get(self.selection.entry)
                .is_some_and(|entry: &EntryView| {
                    matches!(entry.bars_as_composed, BarsAsComposed::LinesDiffer { .. })
                })
    }

    /// An edit of the section shown while its lines' repeat signs differ
    /// is refused, and the refusal said: a bar on screen may be a bar
    /// played again, so an edit there would change bars not seen. Esc
    /// settles it first.
    fn refused_while_repeat_signs_differ(&mut self, command: Command) -> bool {
        if !(self.repeat_signs_differ_here() && self.edits_notes_or_bars(command)) {
            return false;
        }
        self.say(
            MessageKind::Problem,
            String::from(
                "Press Esc first: the lines' repeat signs differ. Esc replaces them with the bars \
                 written out.",
            ),
        );
        true
    }

    /// Whether `command` would change the notes or bars of the section
    /// shown. Copying them changes nothing.
    fn edits_notes_or_bars(&self, command: Command) -> bool {
        matches!(
            command,
            Command::Commit
                | Command::ConvertLineForm
                | Command::BassFromRoots
                | Command::CycleAccent
                | Command::ToggleRest
        ) || (command != Command::CopyNotes && self.as_note_command(command).is_some())
    }

    /// Esc while the lines' repeat signs differ: every repeat sign in the
    /// section replaced with the bars written out, so each bar on screen
    /// is a bar of the song text. Nothing that plays changes.
    fn write_out_differing_repeat_signs(&mut self) {
        let Some(section_name) = self
            .timeline()
            .entries
            .get(self.selection.entry)
            .map(|entry: &EntryView| entry.section_name.clone())
        else {
            return;
        };
        match differing_repeat_signs::write_out_section_repeat_signs(
            self.document.text(),
            self.document.source(),
            &section_name,
        ) {
            Ok((text, tracks)) => {
                let quoted: Vec<String> = tracks
                    .iter()
                    .map(|track: &String| format!("\"{track}\""))
                    .collect();
                self.take(
                    text,
                    &format!(
                        "{} in \"{section_name}\": repeat signs replaced with the bars written out",
                        quoted.join(", ")
                    ),
                );
            }
            Err(problem) => self.say(
                MessageKind::Problem,
                format!("Repeat signs not replaced: {problem}."),
            ),
        }
    }

    /// Where the editor is, for a logged message: the mode, the section,
    /// the bars and the track selected. Bars count from 1, as on screen.
    #[must_use]
    pub fn where_now(&self) -> Vec<String> {
        let mut lines: Vec<String> = vec![format!(
            "Screen: {} {}{}",
            self.mode.key_name(),
            self.mode.title(),
            if self.pane == Pane::Library {
                ", library pane"
            } else {
                ""
            }
        )];
        let timeline: &Timeline = self.timeline();
        if let Some(entry) = timeline.entries.get(self.selection.entry) {
            let shown_as: &str = if self.composed_section.is_some() {
                "as composed"
            } else {
                "as it plays"
            };
            lines.push(format!(
                "Section: \"{}\" ({shown_as}, entry {} of {}), time through {}",
                entry.section_name,
                self.selection.entry + 1,
                timeline.entries.len(),
                self.selection.pass_number
            ));
            lines.push(format!(
                "Bars selected: {} to {} of {} as played",
                self.selection.first_bar + 1,
                self.selection.last_bar + 1,
                entry.bar_count()
            ));
        }
        if let Some(track) = timeline.tracks.get(self.selection.track) {
            lines.push(format!(
                "Track: \"{}\", elements {} to {} selected",
                track.name,
                self.selection.element + 1,
                self.selection.last_element + 1
            ));
        }
        if let Some(preview) = &self.preview {
            lines.push(format!("Preview: {}", preview.label));
        }
        lines
    }

    /// The meter of the selected bars, which the rhythm browser matches.
    #[must_use]
    pub fn selected_meter(&self) -> Option<TimeSignature> {
        let entry: &EntryView = self.timeline.entries.get(self.selection.entry)?;
        entry
            .bars
            .get(self.selection.first_bar)
            .map(|bar| bar.meter)
            .or(entry.meter)
    }

    #[must_use]
    pub fn library_rows(&self) -> Vec<LibraryRow> {
        self.libraries.rows(self.tab, self.selected_meter())
    }

    #[must_use]
    pub fn library_cursor(&self) -> usize {
        self.cursors[tab_index(self.tab)]
    }

    fn first_item_row(&self, tab: LibraryTab) -> usize {
        self.libraries
            .rows(tab, self.selected_meter())
            .iter()
            .position(|row: &LibraryRow| !matches!(row, LibraryRow::Heading(_)))
            .unwrap_or(0)
    }

    /// The text after an outside change to the file.
    pub fn reload(&mut self, text: String) {
        match self.document.reload(text) {
            Ok(()) => {
                self.after_document_change();
                self.say(MessageKind::Done, String::from("Reloaded the song file."));
            }
            Err(refused) => self.say(
                MessageKind::Problem,
                format!(
                    "The file changed but has mistakes; still showing the last good version. {}",
                    refused.messages.join(" ")
                ),
            ),
        }
    }

    /// After the text has been saved.
    pub fn mark_saved(&mut self) {
        self.document.mark_saved();
    }

    /// The key (B, S, `"`, B I) waiting for the key that says what to do.
    #[must_use]
    pub fn operator(&self) -> Option<Operator> {
        self.operator
    }

    /// Starts or ends the waiting key (B, S, `"`, B I); `true` when
    /// `command` did only that. Any other command ends the wait, except
    /// those that may be pressed again while it lasts: moving bars, a
    /// repeat's plays and the section step, so B → → → moves a bar three
    /// places, and inserting bars, so B I → → inserts two and ← then takes
    /// one back.
    fn operator_command(&mut self, command: Command) -> bool {
        match command {
            Command::StartOperator(operator) => {
                self.operator = Some(operator);
                self.bar_insert_run = None;
                true
            }
            Command::EndOperator { escape } => {
                self.bar_insert_run = None;
                if let Some(operator) = self.operator.take()
                    && !escape
                {
                    self.say(
                        MessageKind::Problem,
                        format!(
                            "That key does nothing after {}. Nothing done.",
                            operator.keys()
                        ),
                    );
                }
                true
            }
            Command::MoveBars(_) | Command::RepeatGroupPlays(_) | Command::StepSection(_) => false,
            // B I waits for the next arrow after an insert; the insert may
            // instead ask at a repeat's edge (RepeatEdge).
            Command::InsertBar(_) => {
                self.operator = Some(Operator::InsertBar);
                false
            }
            _ => {
                self.operator = None;
                self.bar_insert_run = None;
                false
            }
        }
    }

    /// A click on a library row: it is browsed, unless it is a heading.
    fn select_library_row(&mut self, row: usize) {
        if self.mode == Mode::ComposeSections {
            self.say(MessageKind::Problem, String::from(NO_LIBRARY_IN_F2));
            return;
        }
        let rows: Vec<LibraryRow> = self.library_rows();
        if rows
            .get(row)
            .is_some_and(|row: &LibraryRow| !matches!(row, LibraryRow::Heading(_)))
        {
            self.cursors[tab_index(self.tab)] = row;
            self.pane = Pane::Library;
            self.refresh_preview();
        }
    }

    /// A problem said stays on screen only until the next key, Esc
    /// included; the message list (Ctrl+?) keeps it.
    fn clear_problem(&mut self) {
        if self
            .message
            .as_ref()
            .is_some_and(|message: &Message| message.kind == MessageKind::Problem)
        {
            self.message = None;
        }
    }

    /// Carries out one command. When it moves the selection onto a cue of
    /// a cue line and says nothing itself, the message line shows the cue's
    /// name, value and hint (`Cue_Spec.md`, section 5).
    pub fn handle(&mut self, command: Command) {
        let before: (usize, SelectedLine, usize) = (
            self.selection.entry,
            self.selection.line,
            self.selection.element,
        );
        let said_before: u64 = self.messages_said_count;
        self.handle_command(command);
        let after: (usize, SelectedLine, usize) = (
            self.selection.entry,
            self.selection.line,
            self.selection.element,
        );
        if after != before
            && self.messages_said_count == said_before
            && let Some(words) = self.selected_cue_words()
        {
            self.show(words);
        }
    }

    /// The selected cue of a cue line in words: `"ArpDiv" 82: Arp
    /// division`, or its name and value when its definition gives no hint.
    #[must_use]
    pub fn selected_cue_words(&self) -> Option<String> {
        if self.mode != Mode::SectionEditor || self.cue_dialog.is_some() {
            return None;
        }
        let line: CueLine = self.selected_cue_line()?;
        let element: usize = self.selection.element.min(self.selection.last_element);
        let cue = self
            .timeline
            .entries
            .get(self.selection.entry)?
            .bars
            .iter()
            .filter_map(|bar| bar.tracks.get(self.selection.track))
            .flat_map(|track_bar| track_bar.cue_lines.iter())
            .filter(|cue_line| cue_line.number == line.number)
            .flat_map(|cue_line| cue_line.elements.iter())
            .find(|view| view.line_element_index == element)?
            .cue
            .clone()?;
        let value: String = cue
            .value
            .map_or_else(String::new, |value| format!(" {value}"));
        let hint: Option<String> = self
            .document
            .song()
            .cue_definitions()
            .iter()
            .find(|definition| definition.name() == cue.name)
            .and_then(|definition| definition.hint())
            .map(|hint| hint.text().to_string());
        Some(match hint {
            Some(hint) => format!("\"{}\"{value}: {hint}", cue.name),
            None => format!("\"{}\"{value}", cue.name),
        })
    }

    /// Shows `text` on the message line without putting it in the message
    /// log: it says where the selection is, which changes with every key.
    fn show(&mut self, text: String) {
        self.messages_said_count += 1;
        self.message = Some(Message {
            kind: MessageKind::Done,
            text,
            number: self.messages_said_count,
        });
    }

    fn handle_command(&mut self, command: Command) {
        self.clear_problem();
        if self.operator_command(command) {
            return;
        }
        // A bar held over full is asked about before it is left; an open
        // chooser or text entry takes the keys first; then Ins and Shift+Delete,
        // the line commands.
        if self.held_or_entry_takes(command) || self.line_command(command) {
            return;
        }
        if self.refused_while_repeat_signs_differ(command) {
            return;
        }
        if command == Command::ConvertLineForm {
            self.convert_line_form();
            return;
        }
        if let Some(note_command) = self.as_note_command(command) {
            self.form_change_asked = None;
            self.note_command(note_command);
            return;
        }
        self.form_change_asked = None;
        match command {
            Command::SetMode(mode) => self.set_mode(mode),
            Command::ToggleSectionOnly
            | Command::ExtendLines(_)
            | Command::SelectRow
            | Command::SelectColumn
            | Command::RestoreCompose => self.compose_command(command),
            Command::StaffBarWidth(steps) => self.change_staff_bar_width(steps),
            Command::SwitchPane => self.switch_pane(),
            Command::SetTab(tab) => {
                self.tab = tab;
                self.refresh_preview_if_browsing();
            }
            Command::NextTab => {
                self.tab = match self.tab {
                    LibraryTab::Progressions => LibraryTab::Rhythms,
                    LibraryTab::Rhythms => LibraryTab::Progressions,
                };
                self.refresh_preview_if_browsing();
            }
            Command::Left | Command::Right | Command::Up | Command::Down => self.arrow(command),
            Command::ExtendLeft if self.mode == Mode::SectionEditor => self.extend_notes(-1),
            Command::ExtendRight if self.mode == Mode::SectionEditor => self.extend_notes(1),
            Command::ExtendLeft => self.extend(-1),
            Command::ExtendRight => self.extend(1),
            Command::ExtendBars(delta) => self.extend_note_bars(isize::from(delta)),
            Command::StepBar(delta) => self.step_note_bar(isize::from(delta)),
            Command::NoteEdge { end, section } => self.note_edge(end, section),
            Command::TrackEdge { end } => {
                let last: usize = self.timeline.tracks.len().saturating_sub(1);
                // Through SelectTrack, so a bar held over full is asked
                // about before it is left.
                self.handle(Command::SelectTrack(if end { last } else { 0 }));
            }
            Command::ToggleLineMute => self.toggle_line_mute(),
            Command::Commit => self.commit(),
            Command::Cancel => self.cancel(),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::SelectEntry(entry) => self.select(entry, 0, None, None),
            Command::SelectBar { entry, bar } => self.select(entry, bar, None, None),
            Command::SelectTrack(track) => self.select_track(track),
            Command::SelectElement {
                entry,
                bar,
                track,
                element,
                pass_number,
            } => self.select_element(entry, bar, track, element, pass_number),
            Command::SelectLibraryRow(row) => self.select_library_row(row),
            Command::Arrange(_) | Command::ArrangeClick { .. } => self.arrange_command(command),
            Command::AskDeleteSection => self.ask_delete_section(),
            Command::AskSectionSettings => self.ask_section_settings(ArrangeKey::SectionSettings),
            Command::AskSectionKey => self.ask_section_settings(ArrangeKey::SectionKey),
            Command::OpenSectionTempo => self.open_section_tempo(),
            Command::StepSection(delta) => {
                self.drop_preview();
                if self.composed_section.is_some() {
                    self.step_composed_section(isize::from(delta));
                } else {
                    self.step_entry(isize::from(delta));
                }
            }
            Command::ShowSectionAsComposed => {
                if let Some(name) = self.selected_section().map(|s| s.name().to_string()) {
                    self.show_composed(&name);
                    self.say(
                        MessageKind::Done,
                        format!("\"{name}\" as composed: an edit here is written as it is."),
                    );
                }
            }
            Command::SelectCompositionEntry(entry) => self.show_entry(entry),
            Command::ExtendEntries(delta) => self.extend_entries(delta),
            Command::ExtendEntriesTo(to) => self.extend_entries_to(to),
            Command::ToggleLoopEntries | Command::ClearLoop => self.loop_command(command),
            // Only an open field or dynamics dialog takes these; it is asked
            // before this.
            Command::EntryKey(_)
            | Command::DynamicsClick(_)
            | Command::MeterClick(_)
            | Command::CueClick(_) => {}
            musical => self.musical(musical),
        }
    }

    /// Tab: the keys go to the library pane, or back to the main one.
    fn switch_pane(&mut self) {
        // F2 works on a block of lines and bars, and takes nothing from the
        // libraries.
        if self.mode == Mode::ComposeSections && self.pane == Pane::Main {
            self.say(MessageKind::Problem, String::from(NO_LIBRARY_IN_F2));
            return;
        }
        self.pane = match self.pane {
            Pane::Main => Pane::Library,
            Pane::Library => Pane::Main,
        };
        if self.pane == Pane::Library {
            self.refresh_preview();
        } else {
            self.drop_preview();
        }
    }

    /// The command as an edit of notes or bars, when it is one: the
    /// Section Editor's own keys, and in it the accent, rest and interval
    /// keys, which edit the selected notes.
    fn as_note_command(&self, command: Command) -> Option<Command> {
        let in_section_editor: bool = self.mode == Mode::SectionEditor;
        match command {
            Command::Length(_)
            | Command::InsertNote { .. }
            | Command::DeleteNotes { .. }
            | Command::Mark(_)
            | Command::OctaveAnnotation
            | Command::InsertBar(_)
            | Command::DeleteBars
            | Command::DuplicateBars
            | Command::MoveBars(_)
            | Command::CopyNotes
            | Command::CutNotes
            | Command::PasteNotes
            | Command::WrapFunction
            | Command::EditAsText
            | Command::RepeatSigns
            | Command::RepeatGroupPlays(_)
            | Command::BarAgain
            | Command::OpenTempoMark
            | Command::OpenDynamics
            | Command::OpenMeter
            | Command::HeldCut
            | Command::HeldUndo => Some(command),
            Command::CycleAccent if in_section_editor => Some(Command::Mark(MarkKey::Accent)),
            Command::ToggleRest | Command::Move(_) | Command::ChordTone(_) if in_section_editor => {
                Some(command)
            }
            _ => None,
        }
    }

    /// Esc: the preview dropped; in the Section Editor, on a section whose
    /// lines' repeat signs differ, the signs replaced with the bars written
    /// out; else the selection back to one bar and note.
    fn cancel(&mut self) {
        if self.preview.is_some() {
            self.drop_preview();
            self.say(MessageKind::Done, String::from("Preview dropped."));
        } else if self.repeat_signs_differ_here() {
            self.write_out_differing_repeat_signs();
        } else {
            self.selection.last_bar = self.selection.first_bar;
            self.selection.anchor_bar = self.selection.first_bar;
            self.selection.last_element = self.selection.element;
            self.selection.last_track = None;
            self.selection.entry_range_anchor = None;
            self.pane = Pane::Main;
        }
    }

    fn undo(&mut self) {
        if self.held.is_some() {
            self.undo_held();
            return;
        }
        self.drop_preview();
        match self.document.undo() {
            Some(what) => {
                self.after_document_change();
                self.say(MessageKind::Done, format!("Undone: {what}."));
            }
            None => self.say(MessageKind::Problem, String::from("Nothing to undo.")),
        }
    }

    fn redo(&mut self) {
        self.drop_preview();
        match self.document.redo() {
            Some(what) => {
                self.after_document_change();
                self.say(MessageKind::Done, format!("Redone: {what}."));
            }
            None => self.say(MessageKind::Problem, String::from("Nothing to redo.")),
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode_before_question = None;
        self.mode_before_settings = None;
        self.drop_preview();
        self.arrange.close_dialog();
        if mode == Mode::ArrangeSongSections {
            self.arrange_select_entry_row();
        }
        // Each time F2 opens from another mode, the song as it is then is
        // kept, so Ctrl+R can bring it back.
        if mode == Mode::ComposeSections && self.mode != Mode::ComposeSections {
            self.compose_snapshot = Some(self.document.text().to_string());
        }
        self.mode = mode;
        self.zoom = mode.view();
        self.tab = mode.tab();
        // F2 has no library to browse.
        if mode == Mode::ComposeSections {
            self.pane = Pane::Main;
        }
        self.say(
            MessageKind::Done,
            format!("{} {}.", mode.key_name(), mode.title()),
        );
    }

    /// Shift+Delete: the delete question is F1's, since the composition is
    /// edited there. Cancelling it goes back to the mode it was asked from.
    fn ask_delete_section(&mut self) {
        if self.mode != Mode::ArrangeSongSections {
            let before: Mode = self.mode;
            self.set_mode(Mode::ArrangeSongSections);
            self.mode_before_question = Some(before);
        }
        self.arrange_command(Command::Arrange(ArrangeKey::DeleteSection));
    }

    /// S in F3: the section settings form is F1's, on the selected entry;
    /// when it closes, written or cancelled, F3 comes back.
    fn ask_section_settings(&mut self, key: ArrangeKey) {
        let before: Mode = self.mode;
        if before != Mode::ArrangeSongSections {
            self.set_mode(Mode::ArrangeSongSections);
            self.mode_before_settings = Some(before);
        }
        self.arrange_command(Command::Arrange(key));
    }

    /// A key or click in F1, handed to its editor; what it asks is written.
    fn arrange_command(&mut self, command: Command) {
        let rows: Vec<ArrangeRow> = self.arrange_rows();
        let context: ArrangeContext =
            arrange_context(&rows, &self.composition, self.document.source());
        let request: Option<ArrangeRequest> = match command {
            Command::Arrange(key) => self.arrange.key(key, &context),
            Command::ArrangeClick { target, double } => {
                self.arrange.click(target, double, &context)
            }
            _ => None,
        };
        let text_before: Option<String> = self
            .mode_before_question
            .map(|_| self.document.text().to_string());
        self.carry_out_arrange(request);
        // The delete question asked from another mode has closed: cancelled
        // (nothing written), go back there; done, stay in F1 to see it.
        if let (Some(before), Some(text_before)) = (self.mode_before_question, text_before)
            && !self.arrange.has_dialog()
        {
            if self.document.text() == text_before {
                self.set_mode(before);
            } else {
                self.mode_before_question = None;
            }
        }
        // The section settings form opened from F3 has closed: back there,
        // keeping the message that says what was written.
        if let Some(before) = self.mode_before_settings
            && !self.arrange.has_dialog()
        {
            self.mode_before_settings = None;
            self.mode = before;
            self.zoom = before.view();
            self.tab = before.tab();
        }
    }

    // ---- F1 Arrange Song Sections ---------------------------------------

    /// The composition's rows, as F1 shows them.
    #[must_use]
    pub fn arrange_rows(&self) -> Vec<ArrangeRow> {
        arrangement_rows(
            self.document.text(),
            self.document.source(),
            self.document.song(),
            &self.composition,
        )
    }

    /// F1's selected row and cell, and its open dialog.
    #[must_use]
    pub fn arrange(&self) -> &ArrangeEditor {
        &self.arrange
    }

    /// Whether F1 has a dialog open: then typed text goes to it.
    #[must_use]
    pub fn arrange_has_dialog(&self) -> bool {
        self.mode == Mode::ArrangeSongSections && self.arrange.has_dialog()
    }

    /// Text typed while an F1 dialog, or a field at the bottom of the
    /// screen, is open.
    pub fn type_text(&mut self, typed: &str) {
        if self.type_into_tempo_mark(typed)
            || self.type_into_section_tempo(typed)
            || self.type_into_cue_dialog(typed)
            || self.type_into_entry(typed)
        {
            return;
        }
        if self.arrange_has_dialog() {
            self.arrange.type_text(typed);
        }
    }

    /// Puts F1's selection on the row of what the editors show: the
    /// selected entry, or the section shown as composed in the sections list.
    fn arrange_select_entry_row(&mut self) {
        let rows: Vec<ArrangeRow> = self.arrange_rows();
        if let Some(row) = rows.iter().position(|row: &ArrangeRow| match row {
            ArrangeRow::Section(section) => {
                self.composed_section.as_deref() == Some(section.section_name.as_str())
            }
            ArrangeRow::Entry(entry) => {
                self.composed_section.is_none() && entry.entry_index == self.selection.entry
            }
            _ => false,
        }) {
            self.arrange.row = row;
        }
        self.arrange.clamp(&rows);
    }

    /// What the editors show follows F1's row: an entry row, that entry as
    /// it plays, so Play and the form strip use it; a row of the sections
    /// list, that section as composed.
    fn follow_arrange_row(&mut self) {
        let rows: Vec<ArrangeRow> = self.arrange_rows();
        self.arrange.clamp(&rows);
        match rows.get(self.arrange.row) {
            Some(ArrangeRow::Entry(entry)) if self.composed_section.is_some() => {
                self.show_entry(entry.entry_index);
            }
            Some(ArrangeRow::Entry(entry)) => {
                // Another entry row: the range of entries goes back to one.
                if entry.entry_index != self.selection.entry {
                    self.selection.entry_range_anchor = None;
                }
                self.selection.entry = entry.entry_index;
                self.clamp_selection();
            }
            Some(ArrangeRow::Section(SectionRow { section_name, .. })) => {
                let name: String = section_name.clone();
                self.show_composed(&name);
            }
            _ => {}
        }
    }

    fn carry_out_arrange(&mut self, request: Option<ArrangeRequest>) {
        match request {
            None => {}
            Some(ArrangeRequest::Say(kind, text)) => self.say(kind, text),
            Some(ArrangeRequest::Edit { edit, then_row }) => {
                let written: Result<(String, String), String> = write_arrange_edit(
                    &edit,
                    self.document.text(),
                    self.document.source(),
                    self.document.song(),
                );
                match written {
                    Ok((text, what)) => {
                        let before: String = self.document.text().to_string();
                        // A section shown as composed keeps its view when
                        // it is renamed.
                        let renamed: Option<(&str, &str)> = match &edit {
                            ArrangeEdit::Rename { old_name, new_name } => {
                                Some((old_name.as_str(), new_name.as_str()))
                            }
                            ArrangeEdit::SectionSettings {
                                section_name,
                                section,
                            } => Some((section_name.as_str(), section.name.as_str())),
                            _ => None,
                        };
                        if let Some((old_name, new_name)) = renamed
                            && self.composed_section.as_deref() == Some(old_name)
                        {
                            self.composed_section = Some(new_name.to_string());
                        }
                        self.take(text, &what);
                        if self.document.text() != before {
                            // Kept: a dialog left open for a correction
                            // (the new-section form) has done its work; a
                            // notice may say what was made.
                            self.arrange.edit_kept(&edit);
                            if let Some(row) = then_row {
                                self.arrange.row = row;
                            }
                        }
                    }
                    Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
                }
            }
        }
        self.follow_arrange_row();
    }

    fn musical(&mut self, command: Command) {
        self.drop_preview();
        // A section shown as composed has no entry selected: what an entry
        // writes (its repeat, mute, place, key or tempo) is set on an entry.
        let entry_moving: bool = self.zoom == Zoom::Form
            && matches!(
                command,
                Command::Move(_)
                    | Command::KeyBySemitones(_)
                    | Command::KeyByFifths(_)
                    | Command::Tempo(_)
            );
        let entry_command: bool = matches!(
            command,
            Command::Repeat(_) | Command::MoveEntry(_) | Command::DuplicateEntry
        );
        if let Some(name) = self.composed_section.as_deref()
            && (entry_moving || entry_command)
        {
            let text: String = if matches!(command, Command::Repeat(_)) {
                // [ and ] are easily taken for the repeat signs' plays.
                format!(
                    "[ ] set how often an entry plays, and \"{name}\" is shown as composed. \
                     For the repeat signs, use B + or B -."
                )
            } else {
                format!(
                    "\"{name}\" is shown as composed, so no entry is selected. Select an entry \
                     row in F1 first."
                )
            };
            self.say(MessageKind::Problem, text);
            return;
        }
        let result: Result<(String, String), String> = match command {
            Command::Move(step) => self.move_selected(step),
            Command::ChordTone(steps) => self.move_by_chord_tones(steps),
            Command::KeyBySemitones(semitones) => self.change_key(semitones, false),
            Command::KeyByFifths(fifths) => self.change_key(fifths, true),
            Command::Tempo(beats_per_minute) => self.change_tempo(beats_per_minute),
            Command::Repeat(delta) => self.change_repeat(delta),
            Command::MoveEntry(delta) => self.move_selected_entry(delta),
            Command::DuplicateEntry => duplicate_entry(
                self.document.text(),
                self.document.source(),
                self.selection.entry,
            )
            .map(|text| (text, String::from("Entry written again after itself"))),
            Command::CycleAccent => self.accent_selected(),
            Command::ToggleRest => self.toggle_selected_rest(),
            Command::BassFromRoots => self.with_target(|target| {
                bass_from_roots(target).map(|text| {
                    (
                        text,
                        String::from("Bass line set to the roots of the lead's chords"),
                    )
                })
            }),
            Command::NewSectionFromProgression => self.new_section(),
            _ => return,
        };
        match result {
            Ok((text, what)) => self.take(text, &what),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
        if command == Command::MoveEntry(1) || command == Command::MoveEntry(-1) {
            let delta: isize = if command == Command::MoveEntry(1) {
                1
            } else {
                -1
            };
            if let Some(entry) = self.selection.entry.checked_add_signed(delta)
                && entry < self.timeline.entries.len()
                && self
                    .message
                    .as_ref()
                    .is_some_and(|message| message.kind == MessageKind::Done)
            {
                self.selection.entry = entry;
            }
        }
    }

    /// Edits the song's text with `edit` (given the text, where things are
    /// in it, and the song as read) and takes the result, saying `what` was
    /// done, or says `failed` and why not. True when the text changed.
    pub fn edit_text(
        &mut self,
        what: &str,
        failed: &str,
        edit: impl FnOnce(&str, &SongSource, &Song) -> Result<String, String>,
    ) -> bool {
        let before: String = self.document.text().to_string();
        match edit(
            self.document.text(),
            self.document.source(),
            self.document.song(),
        ) {
            Ok(text) => match self.document.replace(text, what) {
                Ok(()) => {
                    self.after_document_change();
                    self.say(MessageKind::Done, format!("{what}."));
                }
                Err(refused) => {
                    // The reader's reasons name text lines, which the
                    // dialog that asked does not show: the dialog says only
                    // that the song would not accept it, and the reasons go
                    // to the terminal.
                    eprintln!("{what}: refused. {}", refused.messages.join("; "));
                    self.say(
                        MessageKind::Problem,
                        format!("{failed}. The song would not accept it."),
                    );
                }
            },
            Err(problem) => self.say(MessageKind::Problem, format!("{failed}. {problem}")),
        }
        self.document.text() != before
    }

    /// Takes a new text into the song, or says why it was refused.
    fn take(&mut self, text: String, what: &str) {
        self.take_and_tell(text, what, &[]);
    }

    /// Takes a new text into the song, as `take` does, and adds `also` to
    /// the message: sentences on what the edit changed besides `what`.
    fn take_and_tell(&mut self, text: String, what: &str, also: &[String]) {
        match self.document.replace(text, what) {
            Ok(()) => {
                self.after_document_change();
                let mut said: String = format!("{what}.");
                for sentence in also {
                    said.push(' ');
                    said.push_str(sentence);
                    said.push('.');
                }
                self.say(MessageKind::Done, said);
            }
            Err(refused) => self.say(
                MessageKind::Problem,
                format!("{what}: not done. {}", refused.messages.join(" ")),
            ),
        }
    }

    fn after_document_change(&mut self) {
        self.rebuild_timeline();
        self.clamp_selection();
    }

    /// The timeline of the song as read, with the held line in place of
    /// the one read while a bar is over full.
    fn rebuild_timeline(&mut self) {
        self.composition = Timeline::build(
            self.document.song(),
            self.document.source(),
            self.document.text(),
        );
        self.timeline = self.shown_timeline_of(
            self.document.song(),
            self.document.source(),
            self.document.text(),
            &self.composition,
        );
        // A section no longer there (deleted, or renamed outside the view)
        // leaves the composed view for the composition.
        if self
            .composed_section
            .as_deref()
            .is_some_and(|name: &str| self.document.song().composed_section(name).is_none())
        {
            self.composed_section = None;
        }
        self.show_held();
    }

    fn clamp_selection(&mut self) {
        let entries: usize = self.timeline.entries.len();
        self.selection.entry = self.selection.entry.min(entries.saturating_sub(1));
        let bars: usize = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or(1, EntryView::bar_count)
            .max(1);
        self.selection.first_bar = self.selection.first_bar.min(bars - 1);
        self.selection.last_bar = self
            .selection
            .last_bar
            .clamp(self.selection.first_bar, bars - 1);
        // The Section Editor draws a repeated bar once: a later time through
        // it is selected where it is drawn.
        if self.mode == Mode::SectionEditor
            && let Some(entry) = self.timeline.entries.get(self.selection.entry)
        {
            self.selection.first_bar = entry.drawn_bar_of(self.selection.first_bar);
            self.selection.last_bar = entry
                .drawn_bar_of(self.selection.last_bar)
                .max(self.selection.first_bar);
        }
        self.selection.track = self
            .selection
            .track
            .min(self.timeline.tracks.len().saturating_sub(1));
    }

    fn select_element(
        &mut self,
        entry: usize,
        bar: usize,
        track: usize,
        element: usize,
        pass_number: u32,
    ) {
        self.select(entry, bar, Some(track), Some(element));
        self.selection.pass_number = pass_number;
    }

    fn select(&mut self, entry: usize, bar: usize, track: Option<usize>, element: Option<usize>) {
        // Another entry chosen: the range of entries goes back to one.
        if entry != self.selection.entry {
            self.selection.entry_range_anchor = None;
        }
        self.selection.entry = entry;
        self.selection.first_bar = bar;
        self.selection.last_bar = bar;
        self.selection.anchor_bar = bar;
        self.selection.pass_number = 1;
        self.selection.last_track = None;
        if let Some(track) = track {
            self.selection.track = track;
            self.selection.line = SelectedLine::Notes;
            // A note chosen: the notes are selected, not the line itself.
            self.selection.line_itself = false;
        }
        self.clamp_selection();
        self.selection.element =
            element.unwrap_or_else(|| self.first_element_in(self.selection.first_bar));
        self.selection.last_element = self.selection.element;
        self.refresh_preview_if_browsing();
    }

    fn drop_preview(&mut self) {
        self.preview = None;
    }

    fn refresh_preview_if_browsing(&mut self) {
        if self.pane == Pane::Library {
            self.refresh_preview();
        } else {
            self.drop_preview();
        }
    }

    // ---- Navigation -------------------------------------------------

    fn arrow(&mut self, command: Command) {
        if self.pane == Pane::Library {
            match command {
                Command::Up => self.move_cursor(-1),
                Command::Down => self.move_cursor(1),
                Command::Left | Command::Right => self.handle(Command::NextTab),
                _ => {}
            }
            return;
        }
        self.drop_preview();
        match (self.zoom, command) {
            (Zoom::Form, Command::Left) | (Zoom::Form | Zoom::Harmony, Command::Up) => {
                self.step_entry(-1);
            }
            (Zoom::Form, Command::Right) | (Zoom::Form | Zoom::Harmony, Command::Down) => {
                self.step_entry(1);
            }
            // Note by note only where the notes are edited; the harmony
            // of a track is edited bar by bar.
            (Zoom::Staff, Command::Left) if self.mode == Mode::SectionEditor => {
                self.step_element(-1);
            }
            (Zoom::Staff, Command::Right) if self.mode == Mode::SectionEditor => {
                self.step_element(1);
            }
            (Zoom::Harmony | Zoom::Tracks | Zoom::Staff, Command::Left) => self.step_bar(-1),
            (Zoom::Harmony | Zoom::Tracks | Zoom::Staff, Command::Right) => self.step_bar(1),
            // In the Section Editor, line by line: the cue and meter control
            // lines, then each voice track's notes and dynamics line.
            (Zoom::Staff, Command::Up) if self.mode == Mode::SectionEditor => self.step_line(-1),
            (Zoom::Staff, Command::Down) if self.mode == Mode::SectionEditor => self.step_line(1),
            (Zoom::Tracks | Zoom::Staff, Command::Up) => self.step_track(-1),
            (Zoom::Tracks | Zoom::Staff, Command::Down) => self.step_track(1),
            _ => {}
        }
    }

    fn move_cursor(&mut self, delta: isize) {
        let rows: Vec<LibraryRow> = self.library_rows();
        let mut row: usize = self.library_cursor();
        loop {
            let Some(next) = row
                .checked_add_signed(delta)
                .filter(|next: &usize| *next < rows.len())
            else {
                return;
            };
            row = next;
            if !matches!(rows[row], LibraryRow::Heading(_)) {
                break;
            }
        }
        self.cursors[tab_index(self.tab)] = row;
        self.refresh_preview();
    }

    fn step_entry(&mut self, delta: isize) {
        if let Some(entry) = self.selection.entry.checked_add_signed(delta)
            && entry < self.timeline.entries.len()
        {
            self.select(entry, 0, None, None);
        }
    }

    /// The previous or next section of F1's sections list, as composed;
    /// at either end it stays.
    fn step_composed_section(&mut self, delta: isize) {
        let names: Vec<String> = self
            .document
            .song()
            .composed_sections()
            .iter()
            .map(|section: &Section| section.name().to_string())
            .collect();
        let Some(next) = self
            .composed_section
            .as_deref()
            .and_then(|name: &str| names.iter().position(|listed: &String| listed == name))
            .and_then(|index: usize| index.checked_add_signed(delta))
            .and_then(|index: usize| names.get(index))
        else {
            return;
        };
        let next: String = next.clone();
        self.show_composed(&next);
    }

    fn step_bar(&mut self, delta: isize) {
        let bars: usize = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or(0, EntryView::bar_count);
        let pass_number: u32 = self.selection.pass_number;
        let repeat_count: u32 = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or(1, |entry: &EntryView| entry.repeat_count.max(1));
        // F5's staff writes a repeated entry out, so there the selection goes
        // through each time it plays before leaving it. F3 draws each entry
        // once (EFS-5.12), so there it leaves at the section's end.
        let passes_drawn: bool = self.zoom == Zoom::Staff && self.mode != Mode::SectionEditor;
        // F2 goes round the section, as F3's notes do; another entry is
        // chosen by its block on the form strip, or Ctrl+← or →.
        if self.mode == Mode::ComposeSections {
            let every_bar: Vec<usize> = (0..bars).collect();
            if let Some(bar) = step_round(&every_bar, self.selection.first_bar, delta) {
                self.select(self.selection.entry, bar, None, None);
            }
            return;
        }
        match self.selection.first_bar.checked_add_signed(delta) {
            Some(bar) if bar < bars => {
                self.select(self.selection.entry, bar, None, None);
                self.selection.pass_number = pass_number;
            }
            _ if passes_drawn && delta > 0 && pass_number < repeat_count => {
                self.select(self.selection.entry, 0, None, None);
                self.selection.pass_number = pass_number + 1;
            }
            _ if passes_drawn && delta < 0 && pass_number > 1 => {
                self.select(self.selection.entry, bars.saturating_sub(1), None, None);
                self.selection.pass_number = pass_number - 1;
            }
            _ => {
                // Off the end of the section: on to the next entry's first
                // bar, or back to the previous entry's last.
                let Some(entry) = self
                    .selection
                    .entry
                    .checked_add_signed(delta)
                    .filter(|entry| *entry < self.timeline.entries.len())
                else {
                    return;
                };
                let bar: usize = if delta < 0 {
                    self.timeline.entries[entry].bar_count().saturating_sub(1)
                } else {
                    0
                };
                self.select(entry, bar, None, None);
                // Back into a repeated entry on F5's staff: its last time.
                if passes_drawn && delta < 0 {
                    self.selection.pass_number = self.timeline.entries[entry].repeat_count.max(1);
                }
            }
        }
    }

    /// Shift+← or →: the bar range's moving end one bar left or right, so
    /// the range widens away from the bar it was started from and narrows
    /// back towards it, on either side, within the entry.
    fn extend(&mut self, delta: isize) {
        let bars: usize = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or(0, EntryView::bar_count);
        let selection: &mut Selection = &mut self.selection;
        if selection.anchor_bar != selection.first_bar && selection.anchor_bar != selection.last_bar
        {
            selection.anchor_bar = selection.first_bar;
        }
        let anchor: usize = selection.anchor_bar;
        let end: usize = if anchor == selection.first_bar {
            selection.last_bar
        } else {
            selection.first_bar
        };
        if let Some(new_end) = end.checked_add_signed(delta)
            && new_end < bars
        {
            selection.first_bar = anchor.min(new_end);
            selection.last_bar = anchor.max(new_end);
            self.refresh_preview_if_browsing();
        }
    }

    fn step_track(&mut self, delta: isize) {
        if let Some(track) = self.selection.track.checked_add_signed(delta)
            && track < self.timeline.tracks.len()
        {
            self.handle(Command::SelectTrack(track));
        }
    }

    /// The selected track's elements in the selected entry, as (bar,
    /// element index in the line). A bar written `%` is one place, its
    /// first element: the sign is drawn there, not its notes.
    fn track_elements(&self) -> Vec<(usize, usize)> {
        self.line_element_starts()
            .into_iter()
            .map(|(bar, element, _)| (bar, element))
            .collect()
    }

    /// The selected line's elements in the selected entry, as (bar, element
    /// index in the line, ticks from the bar's start): the track's notes, or
    /// a selected cue line's cues and rests.
    fn line_element_starts(&self) -> Vec<(usize, usize, u64)> {
        let Some(entry) = self.timeline.entries.get(self.selection.entry) else {
            return Vec::new();
        };
        if let Some(cue_line) = self.selected_cue_line() {
            return entry
                .bars
                .iter()
                .enumerate()
                .flat_map(|(bar_index, bar)| {
                    bar.tracks
                        .get(self.selection.track)
                        .and_then(|track_bar| {
                            track_bar
                                .cue_lines
                                .iter()
                                .find(|line| line.number == cue_line.number)
                        })
                        .into_iter()
                        .flat_map(move |line| {
                            line.elements.iter().map(move |element| {
                                (bar_index, element.line_element_index, element.offset_ticks)
                            })
                        })
                })
                .collect();
        }
        entry
            .bars
            .iter()
            .enumerate()
            .flat_map(|(bar_index, bar)| {
                bar.tracks
                    .get(self.selection.track)
                    .into_iter()
                    .flat_map(move |track_bar| {
                        let places: usize = if track_bar.bar_again {
                            1
                        } else {
                            track_bar.elements.len()
                        };
                        track_bar.elements.iter().take(places).map(move |element| {
                            (bar_index, element.line_element_index, element.offset_ticks)
                        })
                    })
            })
            .collect()
    }

    /// The selected bar, and the selected element's ticks from the bar's
    /// start on the selected line (0 when the element is not in that bar).
    pub(super) fn selected_start(&self) -> (usize, u64) {
        let bar: usize = self.selection.first_bar;
        let offset_ticks: u64 = self
            .line_element_starts()
            .into_iter()
            .find(|(element_bar, element, _)| {
                *element_bar == bar && *element == self.selection.element
            })
            .map_or(0, |(_, _, offset_ticks)| offset_ticks);
        (bar, offset_ticks)
    }

    /// On the selected line, the element sounding at `offset_ticks` of bar
    /// `bar`: the last one starting at or before it, or the bar's first.
    pub(super) fn select_element_at(&mut self, (bar, offset_ticks): (usize, u64)) {
        let starts: Vec<(usize, usize, u64)> = self.line_element_starts();
        let chosen: Option<usize> = starts
            .iter()
            .filter(|(element_bar, _, start)| *element_bar == bar && *start <= offset_ticks)
            .map(|(_, element, _)| *element)
            .next_back()
            .or_else(|| {
                starts
                    .iter()
                    .find(|(element_bar, _, _)| *element_bar == bar)
                    .map(|(_, element, _)| *element)
            });
        if let Some(element) = chosen {
            self.select_notes(crate::note_edits::NoteRange::one(element));
        }
    }

    /// The first selected bar of the selected track written `%`, as
    /// played.
    pub(super) fn selected_bar_again(&self) -> Option<usize> {
        let entry: &EntryView = self.timeline.entries.get(self.selection.entry)?;
        (self.selection.first_bar..=self.selection.last_bar).find(|bar_index: &usize| {
            entry
                .bars
                .get(*bar_index)
                .and_then(|bar| bar.tracks.get(self.selection.track))
                .is_some_and(|track_bar| track_bar.bar_again)
        })
    }

    /// The bars of the selected entry the selection steps through: in the
    /// Section Editor each bar as composed once, where it is drawn
    /// (EFS-5.12); elsewhere every bar as played.
    pub(super) fn steppable_bars(&self) -> Vec<usize> {
        let Some(entry) = self.timeline.entries.get(self.selection.entry) else {
            return Vec::new();
        };
        if self.mode == Mode::SectionEditor {
            entry.bars_drawn_once()
        } else {
            (0..entry.bar_count()).collect()
        }
    }

    /// The selected track's elements in the bars the selection steps
    /// through, as (bar, element index in the line).
    pub(super) fn steppable_elements(&self) -> Vec<(usize, usize)> {
        let bars: Vec<usize> = self.steppable_bars();
        self.track_elements()
            .into_iter()
            .filter(|(bar, _)| bars.contains(bar))
            .collect()
    }

    /// Bars `first_bar` to `last_bar` take in a bar the Section Editor does
    /// not draw: a later time through a repeat group. A selection so wide
    /// would edit notes the musician cannot see selected.
    pub(super) fn covers_undrawn_bars(&self, first_bar: usize, last_bar: usize) -> bool {
        let bars: Vec<usize> = self.steppable_bars();
        (first_bar..=last_bar).any(|bar: usize| !bars.contains(&bar))
    }

    fn first_element_in(&self, bar: usize) -> usize {
        self.track_elements()
            .iter()
            .find(|(bar_index, _)| *bar_index == bar)
            .map_or(0, |(_, element)| *element)
    }

    /// The next or previous note of the selected track in the selected
    /// section, round from the last to the first and back: the Section
    /// Editor stays in its section (Ctrl+Left and Ctrl+Right change it). A
    /// track with no notes there steps round its bars instead.
    fn step_element(&mut self, delta: isize) {
        let elements: Vec<(usize, usize)> = self.steppable_elements();
        if elements.is_empty() {
            let bars: Vec<usize> = self.steppable_bars();
            let Some(bar) = step_round(&bars, self.selection.first_bar, delta) else {
                return;
            };
            let pass_number: u32 = self.selection.pass_number;
            self.select(self.selection.entry, bar, None, None);
            self.selection.pass_number = pass_number;
            return;
        }
        let count: isize = isize::try_from(elements.len()).unwrap_or(isize::MAX);
        let next: usize = match elements
            .iter()
            .position(|(_, element)| *element == self.selection.element)
            .and_then(|position: usize| isize::try_from(position).ok())
        {
            // `rem_euclid` keeps the step round: -1 from the first is the last.
            Some(position) => usize::try_from((position + delta).rem_euclid(count)).unwrap_or(0),
            None if delta < 0 => elements.len() - 1,
            None => 0,
        };
        let (bar, element): (usize, usize) = elements[next];
        self.selection.first_bar = bar;
        self.selection.last_bar = bar;
        self.selection.element = element;
        self.selection.last_element = element;
    }

    // ---- Preview and commit -------------------------------------------

    fn refresh_preview(&mut self) {
        let rows: Vec<LibraryRow> = self.library_rows();
        let Some(row) = rows.get(self.library_cursor()).cloned() else {
            self.drop_preview();
            return;
        };
        // With a cue line selected in the Section Editor, a rhythm goes to the
        // cue line; a progression has no chords to give it.
        let on_cue_line: bool =
            self.mode == Mode::SectionEditor && self.selected_cue_line().is_some();
        let result: Result<(String, String), String> = match row {
            LibraryRow::Heading(_) => return,
            LibraryRow::Progression(_) if on_cue_line => Err(String::from(
                "A progression gives chords to a line of notes; a cue line takes rhythms. Select \
                 the notes (Up), or choose a rhythm (Rhythms tab)",
            )),
            LibraryRow::Progression(index) => {
                let Some(progression) = self.libraries.progression(index).cloned() else {
                    return;
                };
                let standard = self.libraries.numeral_standard();
                self.with_target(|target| {
                    apply_progression(target, &progression, standard)
                        .map(|text| (text, format!("Progression \"{}\"", progression.name())))
                })
            }
            LibraryRow::Rhythm { index, fits } => {
                let Some(pattern) = self.libraries.rhythm(index).cloned() else {
                    return;
                };
                if fits && on_cue_line {
                    let rhythm: RhythmBars = RhythmBars::of_pattern(&pattern);
                    self.with_line_target(|target| {
                        rhythm_on_cue_line(target, &rhythm)
                            .map(|text| (text, format!("Rhythm \"{}\"", pattern.name())))
                    })
                } else if fits {
                    let rhythm: RhythmBars = RhythmBars::of_pattern(&pattern);
                    self.with_target(|target| {
                        apply_rhythm(target, &rhythm)
                            .map(|text| (text, format!("Rhythm \"{}\"", pattern.name())))
                    })
                } else {
                    Err(meter_mismatch(&pattern, self.selected_meter()))
                }
            }
        };
        match result {
            Ok((text, label)) => match read_song(self.document.file_name(), &text) {
                Ok(song) => {
                    let source: SongSource = SongSource::read(&text);
                    let composition: Timeline = Timeline::build(&song, &source, &text);
                    let timeline: Timeline =
                        self.shown_timeline_of(&song, &source, &text, &composition);
                    self.say(
                        MessageKind::Done,
                        format!("Preview: {label} on {}. Enter applies it, Esc drops it, Space plays it.", self.where_text()),
                    );
                    self.preview = Some(Preview {
                        label,
                        text,
                        song,
                        timeline,
                        composition,
                    });
                }
                Err(messages) => {
                    self.preview = None;
                    self.say(
                        MessageKind::Problem,
                        format!("{label} cannot go here: {}", messages.join(" ")),
                    );
                }
            },
            Err(why) => {
                self.preview = None;
                self.say(MessageKind::Problem, format!("{why}."));
            }
        }
    }

    fn commit(&mut self) {
        let Some(preview) = self.preview.take() else {
            if self.pane == Pane::Library {
                self.refresh_preview();
                if self.preview.is_some() {
                    self.commit();
                }
            }
            return;
        };
        let what: String = format!("Applied: {} on {}", preview.label, self.where_text());
        self.take(preview.text, &what);
        self.pane = Pane::Main;
    }

    /// What an edit changes now, for the header: always in view, so there
    /// is no doubt where a key press or an applied library row goes.
    #[must_use]
    pub fn editing_text(&self) -> String {
        let entry: Option<&EntryView> = self.timeline.entries.get(self.selection.entry);
        let section: &str = entry.map_or("?", |entry: &EntryView| entry.section_name.as_str());
        let bars: String = if self.selection.bar_count() == 1 {
            format!("bar {}", self.selection.first_bar + 1)
        } else {
            format!(
                "bars {}–{}",
                self.selection.first_bar + 1,
                self.selection.last_bar + 1
            )
        };
        let track: &str = self.target_track_name().unwrap_or("?");
        let sampled: bool = self
            .selected_section()
            .is_some_and(|section: &Section| is_sampled(section, track));
        match self.mode {
            Mode::ArrangeSongSections => format!(
                "Editing: the composition, entry {} \"{section}\"",
                self.selection.entry + 1
            ),
            Mode::ComposeSections => format!("Editing: section \"{section}\""),
            Mode::SectionEditor => {
                let form: &str = if sampled { "sampled" } else { "coupled" };
                let notes: String = if self.selection.last_element == self.selection.element {
                    format!("note {}", self.selection.element + 1)
                } else {
                    format!(
                        "notes {}–{}",
                        self.selection.element + 1,
                        self.selection.last_element + 1
                    )
                };
                let held: String = self
                    .held_description()
                    .map_or_else(String::new, |held: String| format!(" — {held}"));
                // A selected cue line is what a key or a library rhythm
                // changes, so the header names it.
                if let Some(line) = self.selected_cue_line() {
                    let elements: String = notes.replace("note", "element");
                    return format!(
                        "Editing: {} cue line {}, \"{section}\" {bars}, {elements}{held}",
                        line.track_name, line.number
                    );
                }
                format!("Editing: {track} line ({form}), \"{section}\" {bars}, {notes}{held}")
            }
            Mode::SongHarmony => {
                format!("Editing: the song's harmony ({track}, lead), \"{section}\" {bars}")
            }
            Mode::TrackHarmony => {
                let what: &str = if sampled {
                    "its sample source"
                } else {
                    "its chords or notes"
                };
                format!("Editing: {track} harmony ({what}), \"{section}\" {bars}")
            }
        }
    }

    /// "Verse, bars 1–2, Keys" for messages.
    fn where_text(&self) -> String {
        let section: &str = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or("?", |entry: &EntryView| entry.section_name.as_str());
        let bars: String = if self.selection.bar_count() == 1 {
            format!("bar {}", self.selection.first_bar + 1)
        } else {
            format!(
                "bars {}–{}",
                self.selection.first_bar + 1,
                self.selection.last_bar + 1
            )
        };
        let track: &str = self.target_track_name().unwrap_or("?");
        format!("\"{section}\" {bars}, {track}")
    }

    // ---- Targets ---------------------------------------------------------

    /// The section as the selected entry plays it, or as composed while it
    /// is shown so.
    fn selected_section(&self) -> Option<&Section> {
        self.section_of_entry(self.selection.entry)
    }

    /// The track an edit writes: the lead in Song Harmony, else the
    /// selected track.
    fn target_track(&self) -> Option<&Track> {
        let voice_tracks: Vec<&Track> = self
            .document
            .song()
            .tracks()
            .iter()
            .filter(|track: &&Track| matches!(track.kind(), TrackKind::Voice { .. }))
            .collect();
        if self.mode == Mode::SongHarmony {
            return voice_tracks
                .iter()
                .find(|track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
                .copied();
        }
        voice_tracks.get(self.selection.track).copied()
    }

    fn target_track_name(&self) -> Option<&str> {
        self.target_track().map(Track::name)
    }

    /// An edit of the selected track's notes (voice layer 1) in the
    /// selected bars, whichever of its lines is selected; refused in a view
    /// of the section in the other mode (`Target::writable`).
    fn with_target<T>(
        &self,
        operation: impl FnOnce(&Target<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.with_target_to_read(|target: &Target<'_>| {
            target.writable()?;
            operation(target)
        })
    }

    /// The selected track's notes in the selected bars, to read only.
    fn with_target_to_read<T>(
        &self,
        operation: impl FnOnce(&Target<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.target_of_role(FIRST_LAYER, operation)
    }

    /// A note or bar edit of the selected line itself: the track's notes,
    /// or the selected cue line (`Cue_Spec.md`, section 6).
    fn with_line_target<T>(
        &self,
        operation: impl FnOnce(&Target<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.with_line_target_to_read(|target: &Target<'_>| {
            target.writable()?;
            operation(target)
        })
    }

    /// The selected line, to read only.
    fn with_line_target_to_read<T>(
        &self,
        operation: impl FnOnce(&Target<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.target_of_role(self.selected_role()?, operation)
    }

    /// The selected track's line in role `role`, in the selected bars.
    fn target_of_role<T>(
        &self,
        role: LineRole,
        operation: impl FnOnce(&Target<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        let section: &Section = self
            .selected_section()
            .ok_or_else(|| String::from("no section is selected"))?;
        let track: &Track = self
            .target_track()
            .ok_or_else(|| String::from("the song has no voice track to write"))?;
        let target: Target = Target {
            song: self.document.song(),
            text: self.document.text(),
            source: self.document.source(),
            section,
            first_bar: self.selection.first_bar,
            bar_count: self.selection.bar_count(),
            track,
            role,
        };
        operation(&target)
    }

    /// Which line of the selected track the note and bar edits change: a
    /// selected cue line, otherwise the notes (voice layer 1).
    fn selected_role(&self) -> Result<LineRole, String> {
        if self.mode != Mode::SectionEditor {
            return Ok(FIRST_LAYER);
        }
        match self.selected_cue_line() {
            Some(line) => CueLineNumber::new(line.number)
                .map(LineRole::CueLine)
                .map_err(|error| error.to_string()),
            None => Ok(FIRST_LAYER),
        }
    }

    // ---- Musical edits -----------------------------------------------------

    fn move_selected(&self, step: Step) -> Result<(String, String), String> {
        match self.mode {
            // In Compose, the notes and chords of the selected block; the
            // key is K and F.
            Mode::ComposeSections => self.move_block(step),
            // The entry's key.
            Mode::ArrangeSongSections => match step {
                Step::Chromatic(semitones) => self.change_key(semitones, false),
                Step::Diatonic(steps) => self.change_key(steps, true),
                Step::Octave(_) => Err(String::from(
                    "a key has no octave; use Shift (semitones) or Ctrl (fifths)",
                )),
            },
            Mode::SongHarmony => self.with_lead_target(|target| {
                move_contents(target, step, None).map(|text| {
                    (
                        text,
                        format!("Chords of {} {}", self.where_text(), step.describe()),
                    )
                })
            }),
            Mode::TrackHarmony => self.with_target(|target| {
                move_contents(target, step, None).map(|text| {
                    (
                        text,
                        format!("Harmony of {} {}", self.where_text(), step.describe()),
                    )
                })
            }),
            Mode::SectionEditor => {
                let element: usize = self.selection.element;
                self.with_target(|target| {
                    move_contents(target, step, Some(element))
                        .map(|text| (text, format!("Note {} {}", element + 1, step.describe())))
                })
            }
        }
    }

    /// F2: the notes and chords of the selected block (its lines across its
    /// bars) moved by `step`, line by line. The text is read again after
    /// each line, so the next line's move starts from the text as changed.
    fn move_block(&self, step: Step) -> Result<(String, String), String> {
        let voice_tracks = |song: &Song| -> Vec<Track> {
            song.tracks()
                .iter()
                .filter(|track: &&Track| matches!(track.kind(), TrackKind::Voice { .. }))
                .cloned()
                .collect()
        };
        let names: Vec<String> = voice_tracks(self.document.song())
            .iter()
            .map(|track: &Track| track.name().to_string())
            .collect();
        let mut text: String = self.document.text().to_string();
        for track_index in self.selection.tracks() {
            let song: Song =
                read_song("the edited song", &text).map_err(|errors: Vec<String>| {
                    format!(
                        "the song could not be read again after moving a line: {}",
                        errors.join("; ")
                    )
                })?;
            let source: SongSource = SongSource::read(&text);
            let section: &Section = self
                .section_of_entry_in(&song, self.selection.entry)
                .ok_or_else(|| String::from("no section is selected"))?;
            let tracks: Vec<Track> = voice_tracks(&song);
            let track: &Track = tracks
                .get(track_index)
                .ok_or_else(|| format!("the song has no voice track {}", track_index + 1))?;
            let target: Target = Target {
                song: &song,
                text: &text,
                source: &source,
                section,
                first_bar: self.selection.first_bar,
                bar_count: self.selection.bar_count(),
                track,
                role: FIRST_LAYER,
            };
            target.writable()?;
            text = move_contents(&target, step, None)?;
        }
        let block: std::ops::RangeInclusive<usize> = self.selection.tracks();
        let name = |index: usize| -> &str { names.get(index).map_or("?", String::as_str) };
        let lines: String = if block.start() == block.end() {
            name(*block.start()).to_string()
        } else {
            format!("{} to {}", name(*block.start()), name(*block.end()))
        };
        let section: &str = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or("?", |entry: &EntryView| entry.section_name.as_str());
        let bars: String = if self.selection.bar_count() == 1 {
            format!("bar {}", self.selection.first_bar + 1)
        } else {
            format!(
                "bars {}–{}",
                self.selection.first_bar + 1,
                self.selection.last_bar + 1
            )
        };
        Ok((
            text,
            format!("\"{section}\" {bars}, {lines}: {}", step.describe()),
        ))
    }

    fn move_by_chord_tones(&self, steps: i16) -> Result<(String, String), String> {
        let direction: &str = if steps >= 0 { "up" } else { "down" };
        let tone: &str = if steps.unsigned_abs() == 1 {
            "chord tone"
        } else {
            "chord tones"
        };
        let words: String = format!("{direction} {} {tone}", steps.unsigned_abs());
        if self.mode != Mode::SectionEditor {
            return Err(String::from(
                "chord tones move notes: use F3 Section Editor",
            ));
        }
        let element: usize = self.selection.element;
        self.with_target(|target| {
            move_to_chord_tones(target, steps, Some(element))
                .map(|text| (text, format!("Note {} {words}", element + 1)))
        })
    }

    fn with_lead_target(
        &self,
        operation: impl FnOnce(&Target<'_>) -> Result<(String, String), String>,
    ) -> Result<(String, String), String> {
        let section: &Section = self
            .selected_section()
            .ok_or_else(|| String::from("no section is selected"))?;
        let track: &Track = self
            .document
            .song()
            .tracks()
            .iter()
            .find(|track: &&Track| matches!(track.kind(), TrackKind::Voice { lead: true, .. }))
            .ok_or_else(|| String::from("the song has no lead track"))?;
        let target: Target = Target {
            song: self.document.song(),
            text: self.document.text(),
            source: self.document.source(),
            section,
            first_bar: self.selection.first_bar,
            bar_count: self.selection.bar_count(),
            track,
            role: FIRST_LAYER,
        };
        target.writable()?;
        operation(&target)
    }

    /// What the key keys move. In the form view (F1): the entry's own key.
    /// In every other view: the key the selected entry plays. An entry that
    /// plays a key of its own or a key line's gets its own key, one step on
    /// from the key it plays; its section's notes as composed stay, and the
    /// player transposes them. An entry that plays its section's own key,
    /// and a section shown as composed, move the section's key with its
    /// notes.
    fn change_key(&self, amount: i16, by_fifths: bool) -> Result<(String, String), String> {
        let entry: &EntryView = self
            .timeline
            .entries
            .get(self.selection.entry)
            .ok_or_else(|| String::from("no entry is selected"))?;
        let key: Key = entry
            .key
            .ok_or_else(|| format!("\"{}\" has no key to move", entry.section_name))?;
        let new_key: Key = if by_fifths {
            key_by_fifths(key, amount)
        } else {
            transposed_key(key, amount)
        };
        let source: &SongSource = self.document.source();
        let text: &str = self.document.text();
        if self.zoom == Zoom::Form {
            let new_text: String = set_entry_key(
                text,
                source,
                self.selection.entry,
                EntryKeyChoice::SectionKeyOverride(new_key.to_string()),
            )?;
            return Ok((
                new_text,
                format!(
                    "Entry {} \"{}\" now in {new_key} (its written notes stay; zoom in to move the section with its notes)",
                    self.selection.entry + 1,
                    entry.section_name
                ),
            ));
        }
        let plays_section_key: bool = self.section_only()
            || self.composed_section.is_some()
            || self.entry_key_origin().ok_or_else(|| {
                format!(
                    "entry {} is not in the composition",
                    self.selection.entry + 1
                )
            })? == Origin::Section;
        if !plays_section_key {
            let new_text: String = set_entry_key(
                text,
                source,
                self.selection.entry,
                EntryKeyChoice::SectionKeyOverride(new_key.to_string()),
            )?;
            return Ok((
                new_text,
                format!(
                    "Entry {} \"{}\" now plays in {new_key}; the section's notes as composed stay",
                    self.selection.entry + 1,
                    entry.section_name
                ),
            ));
        }
        let section: &Section = self
            .selected_section()
            .ok_or_else(|| String::from("no section is selected"))?;
        // The section's own key moves, not the one a key line above the
        // entry plays it in.
        let key: Key = section.own_key().unwrap_or(key);
        let new_key: Key = if by_fifths {
            key_by_fifths(key, amount)
        } else {
            transposed_key(key, amount)
        };
        // The written notes move with the key, and the chords keep sounding
        // moved by the same interval (Song Notation, section 4).
        let new_text: String = crate::section_transpose::set_section_key_moving_notes(
            text,
            source,
            self.document.song(),
            section.name(),
            new_key,
        )?;
        Ok((
            new_text,
            format!(
                "Section \"{}\" now in {new_key}, its notes moved with it",
                section.name()
            ),
        ))
    }

    /// O in F2: Section Only on or off.
    fn toggle_section_only(&mut self) {
        if self.mode != Mode::ComposeSections {
            self.say(
                MessageKind::Problem,
                String::from("O sets Section Only in F2."),
            );
            return;
        }
        self.section_only = !self.section_only;
        let text: &str = if self.section_only {
            "Section Only: the key keys move the section's own key and notes; entries stay as they are"
        } else {
            "Section Only off: the key keys move the key the entry plays"
        };
        self.say(MessageKind::Done, text.to_string());
    }

    /// Track `track`'s notes line selected, alone, in the selected bars.
    fn select_track(&mut self, track: usize) {
        self.selection.line = SelectedLine::Notes;
        self.selection.last_track = None;
        self.selection.track = track.min(self.timeline.tracks.len().saturating_sub(1));
        self.selection.element = self.first_element_in(self.selection.first_bar);
        self.selection.last_element = self.selection.element;
        self.refresh_preview_if_browsing();
    }

    /// F2's own commands: Section Only, and the block's selection.
    fn compose_command(&mut self, command: Command) {
        match command {
            Command::ToggleSectionOnly => self.toggle_section_only(),
            Command::ExtendLines(delta) => {
                self.block_command(|session| session.extend_lines(delta));
            }
            Command::SelectRow => self.block_command(Session::select_row),
            Command::SelectColumn => self.block_command(Session::select_column),
            Command::RestoreCompose => self.restore_compose(),
            _ => {}
        }
    }

    /// Ctrl+R in F2: the song back as it was when F2 was opened, as one
    /// edit, so Ctrl+Z takes the restore back. The edits made in F2 stay
    /// when F2 is left; the next opening keeps the song as it is then.
    fn restore_compose(&mut self) {
        if self.mode != Mode::ComposeSections {
            self.say(MessageKind::Problem, String::from("Ctrl+R restores in F2."));
            return;
        }
        let Some(snapshot) = self.compose_snapshot.clone() else {
            self.say(
                MessageKind::Problem,
                String::from("Nothing to restore: F2 kept no song when it opened."),
            );
            return;
        };
        if snapshot == self.document.text() {
            self.say(
                MessageKind::Done,
                String::from("Nothing to restore: nothing changed since F2 opened."),
            );
            return;
        }
        self.drop_preview();
        self.take(snapshot, "Restored the song as it was when F2 opened");
    }

    /// A block selection key: F2's only, so elsewhere it says so.
    fn block_command(&mut self, selection: impl FnOnce(&mut Session)) {
        if self.mode != Mode::ComposeSections || self.pane != Pane::Main {
            self.say(
                MessageKind::Problem,
                String::from("Rows, columns and blocks of lines are selected in F2."),
            );
            return;
        }
        self.drop_preview();
        selection(self);
    }

    /// The block's moving end one line down (`delta` 1) or up (-1): the
    /// block widens away from the selected line and narrows back towards
    /// it, above or below it, within the tracks.
    fn extend_lines(&mut self, delta: isize) {
        let end: usize = self.selection.last_track.unwrap_or(self.selection.track);
        if let Some(new_end) = end.checked_add_signed(delta)
            && new_end < self.timeline.tracks.len()
        {
            self.selection.last_track = (new_end != self.selection.track).then_some(new_end);
        }
    }

    /// The selected line across every bar of the entry.
    fn select_row(&mut self) {
        let bars: usize = self
            .timeline
            .entries
            .get(self.selection.entry)
            .map_or(0, EntryView::bar_count);
        self.selection.first_bar = 0;
        self.selection.last_bar = bars.saturating_sub(1);
        self.selection.anchor_bar = 0;
        self.selection.last_track = None;
    }

    /// The selected bars on every line.
    fn select_column(&mut self) {
        let last_track: usize = self.timeline.tracks.len().saturating_sub(1);
        self.selection.track = 0;
        self.selection.line = SelectedLine::Notes;
        self.selection.last_track = (last_track > 0).then_some(last_track);
    }

    /// M in F2: the tracks of the selected block's lines muted for playback,
    /// or, when every one of them is muted already, played again. As in F3,
    /// at once, also while playing, and never written to the song.
    fn toggle_block_mute(&mut self) {
        let names: Vec<String> = self
            .selection
            .tracks()
            .filter_map(|index: usize| self.timeline.tracks.get(index))
            .map(|track| track.name.clone())
            .collect();
        if names.is_empty() {
            self.say(MessageKind::Problem, String::from("No line is selected."));
            return;
        }
        let all_muted: bool = names
            .iter()
            .all(|name: &String| self.muted_tracks.contains(name));
        let listed: String = names
            .iter()
            .map(|name: &String| format!("\"{name}\""))
            .collect::<Vec<String>>()
            .join(", ");
        let text: String = if all_muted {
            for name in &names {
                self.muted_tracks.remove(name);
            }
            format!("{listed} unmuted.")
        } else {
            self.muted_tracks.extend(names);
            format!("{listed} muted.")
        };
        self.say(MessageKind::Done, text);
    }

    /// Whether F2 is in Section Only mode, for the screen's annotation.
    #[must_use]
    pub fn section_only(&self) -> bool {
        self.mode == Mode::ComposeSections && self.section_only
    }

    /// Where the key of the selected composition entry comes from: its own
    /// key, its section's, or the composition's (a key line above it, or the
    /// song's starting key for `use_song_key`), as F1 shows it.
    fn entry_key_origin(&self) -> Option<Origin> {
        self.arrange_rows()
            .iter()
            .find_map(|row: &ArrangeRow| match row {
                ArrangeRow::Entry(entry) if entry.entry_index == self.selection.entry => {
                    Some(entry.key_origin)
                }
                _ => None,
            })
    }

    fn change_tempo(&self, delta: i16) -> Result<(String, String), String> {
        let entry: &EntryView = self
            .timeline
            .entries
            .get(self.selection.entry)
            .ok_or_else(|| String::from("no entry is selected"))?;
        // What changes: the entry's tempo in F1, else the section's own.
        // An entry may play another tempo than its section's (its own, or
        // the song's), so the section's step starts from the section's own
        // tempo where it writes one, never from what the entry plays.
        let now_milli_beats_per_minute: u64 = if self.zoom == Zoom::Form {
            entry.milli_beats_per_minute
        } else {
            entry
                .section_tempo_words
                .as_deref()
                .and_then(crate::composition_edits::milli_beats_per_minute_of)
                .unwrap_or(entry.milli_beats_per_minute)
        };
        // milli-beats/min ÷ 1000 → beats/min, then the change.
        let beats_per_minute: i64 =
            i64::try_from(now_milli_beats_per_minute / 1000).unwrap_or(0) + i64::from(delta);
        if beats_per_minute < 1 {
            return Err(String::from("the tempo cannot go below 1 beat/min"));
        }
        let number: String = beats_per_minute.to_string();
        let source: &SongSource = self.document.source();
        let text: &str = self.document.text();
        if self.zoom == Zoom::Form {
            let new_text: String = set_entry_tempo(
                text,
                source,
                self.selection.entry,
                Some(format!("{number} beats/min")),
            )?;
            return Ok((
                new_text,
                format!(
                    "Entry {} \"{}\" at {number} beats/min",
                    self.selection.entry + 1,
                    entry.section_name
                ),
            ));
        }
        let new_text: String = set_section_tempo(text, source, &entry.section_name, &number)?;
        Ok((
            new_text,
            format!("Section \"{}\" at {number} beats/min", entry.section_name),
        ))
    }

    fn change_repeat(&self, delta: i16) -> Result<(String, String), String> {
        let entry: &EntryView = self
            .timeline
            .entries
            .get(self.selection.entry)
            .ok_or_else(|| String::from("no entry is selected"))?;
        let repeat: i64 = i64::from(entry.repeat_count) + i64::from(delta);
        let repeat: u32 = u32::try_from(repeat.max(0)).unwrap_or(0);
        let text: String = set_entry_repeat(
            self.document.text(),
            self.document.source(),
            self.selection.entry,
            repeat,
        )?;
        let what: String = if repeat == 0 {
            format!(
                "Entry {} \"{}\" muted (repeat 0)",
                self.selection.entry + 1,
                entry.section_name
            )
        } else {
            format!(
                "Entry {} \"{}\" plays {repeat} times",
                self.selection.entry + 1,
                entry.section_name
            )
        };
        Ok((text, what))
    }

    /// M in the Section Editor: the selected line's track muted for
    /// playback, or playing again. A cue line mutes its voice track, notes
    /// and cues together.
    /// Nothing is written to the song. The window hands the muted tracks to
    /// the player: at once while it plays, else with the next Play.
    fn toggle_line_mute(&mut self) {
        if self.mode == Mode::ComposeSections {
            self.toggle_block_mute();
            return;
        }
        if self.mode != Mode::SectionEditor {
            return;
        }
        let track_name: Option<String> = match self.selected_cue_line() {
            Some(line) => Some(line.track_name),
            None => self
                .timeline
                .tracks
                .get(self.selection.track)
                .map(|track| track.name.clone()),
        };
        let Some(track_name) = track_name else {
            self.say(MessageKind::Problem, String::from("No line is selected."));
            return;
        };
        let text: String = if self.muted_tracks.remove(&track_name) {
            format!("\"{track_name}\" unmuted.")
        } else {
            let said: String = format!("\"{track_name}\" muted.");
            self.muted_tracks.insert(track_name);
            said
        };
        self.say(MessageKind::Done, text);
    }

    /// Whether `track_name` is muted (M in the Section Editor).
    #[must_use]
    pub fn is_track_muted(&self, track_name: &str) -> bool {
        self.muted_tracks.contains(track_name)
    }

    /// The tracks muted with M, by name, for the player.
    #[must_use]
    pub fn muted_tracks(&self) -> &BTreeSet<String> {
        &self.muted_tracks
    }

    fn move_selected_entry(&self, delta: i16) -> Result<(String, String), String> {
        let text: String = move_entry(
            self.document.text(),
            self.document.source(),
            self.selection.entry,
            isize::from(delta),
        )?;
        let direction: &str = if delta < 0 { "earlier" } else { "later" };
        Ok((text, format!("Entry moved {direction}")))
    }

    fn accent_selected(&self) -> Result<(String, String), String> {
        if self.mode != Mode::SectionEditor {
            return Err(String::from(
                "accents are set note by note: use F3 Section Editor",
            ));
        }
        let element: usize = self.selection.element;
        self.with_target(|target| {
            cycle_accent(target, element)
                .map(|text| (text, format!("Accent on note {}", element + 1)))
        })
    }

    fn change_staff_bar_width(&mut self, steps: i8) {
        self.staff_bar_width_steps = self
            .staff_bar_width_steps
            .saturating_add(steps)
            .clamp(STAFF_BAR_NARROWEST_STEPS, STAFF_BAR_WIDEST_STEPS);
    }

    /// Asks first, then converts: a conversion rewrites the track's whole
    /// line in the section, so one key press alone never does it.
    fn convert_line_form(&mut self) {
        let Some((section_name, track_name, sampled)) =
            self.selected_section().and_then(|section: &Section| {
                self.target_track().map(|track: &Track| {
                    (
                        section.name().to_string(),
                        track.name().to_string(),
                        is_sampled(section, track.name()),
                    )
                })
            })
        else {
            self.say(
                MessageKind::Problem,
                String::from("Select a track's bar first."),
            );
            return;
        };
        let asked: (String, String) = (section_name.clone(), track_name.clone());
        if self.form_change_asked.as_ref() != Some(&asked) {
            let question: String = if sampled {
                format!(
                    "\"{track_name}\" in \"{section_name}\" is sampled. Press C again to make it coupled: the derived notes are composed into its line and its sample source goes."
                )
            } else {
                format!(
                    "\"{track_name}\" in \"{section_name}\" is coupled. Press C again to make it sampled: a sample source holding its notes, and a rhythm line."
                )
            };
            self.form_change_asked = Some(asked);
            self.say(MessageKind::Done, question);
            return;
        }
        self.form_change_asked = None;
        let result: Result<(String, String), String> = self.with_target(|target| {
            if sampled {
                make_coupled(target).map(|text| {
                    (
                        text,
                        format!("\"{track_name}\" in \"{section_name}\" is now coupled"),
                    )
                })
            } else {
                make_sampled(target).map(|text| {
                    (
                        text,
                        format!("\"{track_name}\" in \"{section_name}\" is now sampled"),
                    )
                })
            }
        });
        match result {
            Ok((text, what)) => self.take(text, &what),
            Err(why) => self.say(MessageKind::Problem, format!("{why}.")),
        }
    }

    fn toggle_selected_rest(&self) -> Result<(String, String), String> {
        if self.mode != Mode::SectionEditor {
            return Err(String::from(
                "rests are changed note by note: use F3 Section Editor",
            ));
        }
        let element: usize = self.selection.element;
        self.with_target(|target| {
            toggle_rest(target, element).map(|(text, now_rest)| {
                let became: &str = if now_rest { "a rest" } else { "a note" };
                (text, format!("Element {} is now {became}", element + 1))
            })
        })
    }

    fn new_section(&self) -> Result<(String, String), String> {
        let rows: Vec<LibraryRow> = self.libraries.rows(LibraryTab::Progressions, None);
        let progression: &Progression = match rows.get(self.cursors[0]) {
            Some(LibraryRow::Progression(index)) => self
                .libraries
                .progression(*index)
                .ok_or_else(|| String::from("the progression is not in the library"))?,
            _ => {
                return Err(String::from(
                    "choose a progression in the library first (Tab, then the Progressions tab)",
                ));
            }
        };
        let entry: &EntryView = self
            .timeline
            .entries
            .get(self.selection.entry)
            .ok_or_else(|| String::from("no entry is selected"))?;
        let meter: TimeSignature = entry.meter.unwrap_or(progression.time_signature());
        let (text, name): (String, String) = new_section_from_progression(
            self.document.song(),
            self.document.text(),
            self.document.source(),
            self.selection.entry,
            progression,
            self.libraries.numeral_standard(),
            meter,
            entry.key,
        )?;
        Ok((
            text,
            format!(
                "New section \"{name}\" from \"{}\" after entry {}",
                progression.name(),
                self.selection.entry + 1
            ),
        ))
    }
}

/// What F1's editor reads of the song. A free function, so the editor (a
/// field of the session) can be borrowed apart from what it reads.
fn arrange_context<'a>(
    rows: &'a [ArrangeRow],
    timeline: &'a Timeline,
    source: &'a SongSource,
) -> ArrangeContext<'a> {
    ArrangeContext {
        sections: &source.sections,
        rows,
        timeline,
        section_names: source
            .sections
            .iter()
            .map(|section| section.name.clone())
            .collect(),
    }
}

/// The bar `delta` places from `current` among `bars`, round from the last
/// to the first and back; from a bar not among them, the first or last.
/// `None` when there are no bars.
pub(super) fn step_round(bars: &[usize], current: usize, delta: isize) -> Option<usize> {
    let count: isize = isize::try_from(bars.len()).ok()?;
    if count == 0 {
        return None;
    }
    let next: usize = match bars
        .iter()
        .position(|bar: &usize| *bar == current)
        .and_then(|position: usize| isize::try_from(position).ok())
    {
        // `rem_euclid` keeps the step round: -1 from the first is the last.
        Some(position) => usize::try_from((position + delta).rem_euclid(count)).ok()?,
        None if delta < 0 => bars.len() - 1,
        None => 0,
    };
    bars.get(next).copied()
}

fn meter_mismatch(pattern: &RhythmPattern, meter: Option<TimeSignature>) -> String {
    let rhythm_meter: TimeSignature = pattern.time_signature();
    match meter {
        Some(meter) => format!(
            "\"{}\" is in {}/{} and these bars are in {}/{}; choose a rhythm in {}/{}",
            pattern.name(),
            rhythm_meter.pulses_per_bar(),
            rhythm_meter.pulses_per_whole_note(),
            meter.pulses_per_bar(),
            meter.pulses_per_whole_note(),
            meter.pulses_per_bar(),
            meter.pulses_per_whole_note()
        ),
        None => format!("\"{}\" does not fit these bars", pattern.name()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = include_str!("../../../songs_canonical/composer/composer_demo.song");
    const PROGRESSIONS: &str =
        include_str!("../../../songs_canonical/composer/composer_progressions.library");
    const RHYTHMS: &str =
        include_str!("../../../songs_canonical/composer/composer_rhythms.library");

    fn session() -> Session {
        let document: SongDocument =
            SongDocument::new("composer_demo.song", DEMO.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        Session::new(document, libraries)
    }

    fn symbols(session: &Session, entry: usize) -> Vec<String> {
        session.timeline().entries[entry]
            .bars
            .iter()
            .map(|bar| {
                bar.chords
                    .iter()
                    .map(|chord| chord.symbol.clone())
                    .collect::<Vec<String>>()
                    .join(" ")
            })
            .collect()
    }

    fn expect_done(session: &Session) {
        let message: &Message = session.message().unwrap();
        assert_eq!(message.kind, MessageKind::Done, "{}", message.text);
    }

    #[test]
    fn browsing_a_progression_previews_it_and_enter_applies_it() {
        let mut session: Session = session();
        assert_eq!(session.selection.entry, 1);
        session.handle(Command::ExtendRight);
        session.handle(Command::ExtendRight);
        session.handle(Command::ExtendRight);
        session.handle(Command::SwitchPane);
        expect_done(&session);
        // The first progression is ii-V-I, over the verse's own rhythm.
        assert_eq!(symbols(&session, 1), vec!["Dm7", "G7", "CM7", "CM7"]);
        assert!(
            session
                .document()
                .text()
                .contains("| I:h /:h | vi:q /:q /:q /:q |")
        );
        session.handle(Command::Down);
        expect_done(&session);
        session.handle(Command::Commit);
        expect_done(&session);
        assert!(session.preview().is_none());
        // The minor ii-V-i, applied.
        assert_eq!(symbols(&session, 1), vec!["Dø7", "G7", "Cm7", "Cm7"]);
        session.handle(Command::Undo);
        assert_eq!(symbols(&session, 1), vec!["C", "Am", "Dm7", "G7"]);
    }

    #[test]
    fn a_section_of_the_sections_list_is_shown_and_edited_as_composed() {
        const COMPOSED_VIEW: &str =
            include_str!("../../../songs_canonical/composer/composed_view.song");
        let document: SongDocument =
            SongDocument::new("composed_view.song", COMPOSED_VIEW.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        let shown_key = |session: &Session| {
            session.timeline().entries[0]
                .key
                .map(|key: Key| key.to_string())
        };
        // F1 opens on the entry, which plays the Riff in A minor.
        assert_eq!(session.composed_section(), None);
        assert_eq!(shown_key(&session).as_deref(), Some("A minor"));
        // Down to the Riff's row of the sections list: the editors show it
        // as composed, in C major.
        let riff_row: usize = session
            .arrange_rows()
            .iter()
            .position(|row: &ArrangeRow| {
                matches!(row, ArrangeRow::Section(section) if section.section_name == "Riff")
            })
            .unwrap();
        while session.arrange().row < riff_row {
            session.handle(Command::Arrange(ArrangeKey::Down));
        }
        assert_eq!(session.composed_section(), Some("Riff"));
        assert_eq!(shown_key(&session).as_deref(), Some("C major"));
        // F3 edits it as composed: the bass a semitone up, written as it is.
        session.handle(Command::SetMode(Mode::SectionEditor));
        assert_eq!(session.composed_section(), Some("Riff"));
        session.handle(Command::SelectTrack(1));
        session.handle(Command::Move(Step::Chromatic(1)));
        expect_done(&session);
        assert!(
            !session
                .document()
                .text()
                .contains("line \"Bass\"  | C2:w |"),
            "{}",
            session.document().text()
        );
        assert_eq!(session.composed_section(), Some("Riff"));
        // Ctrl+Right: the next section of the list, as composed. No entry
        // plays the Sketch, so Play says to add one.
        session.handle(Command::StepSection(1));
        assert_eq!(session.composed_section(), Some("Sketch"));
        assert_eq!(shown_key(&session).as_deref(), Some("D major"));
        assert_eq!(
            session.entry_to_play(false),
            Err(String::from("Add the section to an entry to play"))
        );
        // Back to the Riff; Play goes to the first entry that plays it.
        session.handle(Command::StepSection(-1));
        assert_eq!(session.composed_section(), Some("Riff"));
        assert_eq!(session.entry_to_play(false), Ok(0));
        assert_eq!(session.composed_section(), None);
        assert_eq!(shown_key(&session).as_deref(), Some("A minor"));
        // The Section Key line shows it as composed again; a click on the
        // form strip goes back to the entry.
        session.handle(Command::ShowSectionAsComposed);
        assert_eq!(session.composed_section(), Some("Riff"));
        session.handle(Command::SelectCompositionEntry(0));
        assert_eq!(session.composed_section(), None);
    }

    #[test]
    fn an_edit_in_a_view_of_the_other_mode_is_refused() {
        const OTHER_MODE_VIEW: &str =
            include_str!("../../../songs_canonical/composer/other_mode_view.song");
        let document: SongDocument =
            SongDocument::new("other_mode_view.song", OTHER_MODE_VIEW.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectTrack(1));
        // The second entry plays the C major Riff in A minor: the bass note
        // a semitone up is refused, and the message says where to edit.
        session.handle(Command::SelectEntry(1));
        session.handle(Command::Move(Step::Chromatic(1)));
        assert_eq!(session.document().text(), OTHER_MODE_VIEW);
        let message: &Message = session.message().unwrap();
        assert_eq!(message.kind, MessageKind::Problem, "{}", message.text);
        assert!(
            message.text.contains("composed in C major"),
            "{}",
            message.text
        );
        // The first entry plays it as composed: the same edit is written.
        session.handle(Command::SelectEntry(0));
        session.handle(Command::Move(Step::Chromatic(1)));
        expect_done(&session);
        assert!(
            !session
                .document()
                .text()
                .contains("line \"Bass\"  | C2:w |"),
            "{}",
            session.document().text()
        );
    }

    #[test]
    fn a_rhythm_keeps_the_chords_and_a_bass_follows_the_lead() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectTrack(1));
        session.handle(Command::SwitchPane);
        // Rhythms in 4/4 come first: the whole-note pulse.
        session.handle(Command::Commit);
        expect_done(&session);
        assert!(
            session
                .document()
                .text()
                .contains("line \"Bass\"  | C2:w> | A2:q E2:q A2:q E2:q |")
        );
        session.handle(Command::SelectTrack(0));
        session.handle(Command::SwitchPane);
        session.handle(Command::Down);
        session.handle(Command::Commit);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Keys\"  | I:q> /:q /:q /:q | vi:q /:q /:q /:q |"),
            "{text}"
        );
    }

    const COMPOSE_KEY_TARGET: &str =
        include_str!("../../../songs_canonical/composer/compose_key_target.song");

    /// `compose_key_target.song` in F2, entry `entry` selected.
    fn compose_key_session(entry: usize) -> Session {
        let document: SongDocument =
            SongDocument::new("compose_key_target.song", COMPOSE_KEY_TARGET.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::ComposeSections));
        session.handle(Command::SelectElement {
            entry,
            bar: 0,
            track: 1,
            element: 0,
            pass_number: 1,
        });
        session
    }

    /// The text line that starts with `start`, trimmed.
    fn text_line(session: &Session, start: &str) -> String {
        session
            .document()
            .text()
            .lines()
            .map(str::trim)
            .find(|line: &&str| line.starts_with(start))
            .unwrap()
            .to_string()
    }

    #[test]
    fn f2_key_keys_move_what_the_entry_plays() {
        let melody: &str = "line \"Melody\"  | C5:q E5:q G5:q E5:q | D5:h B4:h |";
        // Entry 2 plays its own D major: K gives it Eb major, and the
        // section's notes as composed stay.
        let mut session: Session = compose_key_session(1);
        session.handle(Command::KeyBySemitones(1));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "\"Verse\"  key"),
            "\"Verse\"  key Eb major"
        );
        assert_eq!(text_line(&session, "line \"Melody\""), melody);
        assert_eq!(
            text_line(&session, "section \"Verse\""),
            "section \"Verse\"  key C major  meter 4/4"
        );
        // Entry 3 plays the key line's E minor: F, a fifth up, gives it its
        // own B minor.
        let mut session: Session = compose_key_session(2);
        session.handle(Command::KeyByFifths(1));
        expect_done(&session);
        assert!(
            session
                .document()
                .text()
                .contains("key E minor\n  \"Verse\"  key B minor\n"),
            "{}",
            session.document().text()
        );
        assert_eq!(text_line(&session, "line \"Melody\""), melody);
        // Entry 4 plays its section's own key: the section's key moves, its
        // notes with it.
        let mut session: Session = compose_key_session(3);
        session.handle(Command::KeyBySemitones(1));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "section \"Verse\""),
            "section \"Verse\"  key Db major  meter 4/4"
        );
        assert_eq!(
            text_line(&session, "line \"Melody\""),
            "line \"Melody\"  | Db5:q F5:q Ab5:q F5:q | Eb5:h C5:h |"
        );
    }

    #[test]
    fn f2_section_only_moves_the_section_and_leaves_the_entries() {
        // Entry 2 plays its own D major. With Section Only on, K moves the
        // section's own key and notes; the entry keeps D major.
        let mut session: Session = compose_key_session(1);
        session.handle(Command::ToggleSectionOnly);
        expect_done(&session);
        assert!(session.section_only());
        session.handle(Command::KeyBySemitones(1));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "\"Verse\"  key"),
            "\"Verse\"  key D major"
        );
        assert_eq!(
            text_line(&session, "section \"Verse\""),
            "section \"Verse\"  key Db major  meter 4/4"
        );
        assert_eq!(
            text_line(&session, "line \"Melody\""),
            "line \"Melody\"  | Db5:q F5:q Ab5:q F5:q | Eb5:h C5:h |"
        );
        // A second O turns it off: the entry's key moves again.
        session.handle(Command::ToggleSectionOnly);
        assert!(!session.section_only());
        session.handle(Command::KeyBySemitones(1));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "\"Verse\"  key"),
            "\"Verse\"  key Eb major"
        );
        // Section Only belongs to F2: elsewhere it is not shown as on.
        session.handle(Command::ToggleSectionOnly);
        session.handle(Command::SetMode(Mode::SongHarmony));
        assert!(!session.section_only());
    }

    #[test]
    fn f2_fifths_round_the_circle_keep_the_notes_on_their_staves() {
        // Entry 1 plays its section's own key. Twelve fifths up come back to
        // C major. Each step moves the notes the way that keeps them nearer
        // the middles of their staves, so they come back where they started,
        // not five octaves lower.
        let mut session: Session = compose_key_session(0);
        for _ in 0..12 {
            session.handle(Command::KeyByFifths(1));
            expect_done(&session);
        }
        assert_eq!(
            text_line(&session, "section \"Verse\""),
            "section \"Verse\"  key C major  meter 4/4"
        );
        assert_eq!(
            text_line(&session, "line \"Melody\""),
            "line \"Melody\"  | C5:q E5:q G5:q E5:q | D5:h B4:h |"
        );
        assert_eq!(
            text_line(&session, "line \"Bass\""),
            "line \"Bass\"  | C3:w | G2:w |"
        );
    }

    #[test]
    fn f2_alt_moves_the_selected_bars_an_octave() {
        // Alt+↑ on the Melody's first bar: that bar's notes an octave up,
        // the second bar and the other lines as they were.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::Move(Step::Octave(1)));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "line \"Melody\""),
            "line \"Melody\"  | C6:q E6:q G6:q E6:q | D5:h B4:h |"
        );
        assert_eq!(
            text_line(&session, "line \"Bass\""),
            "line \"Bass\"  | C3:w | G2:w |"
        );
        session.handle(Command::Move(Step::Octave(-1)));
        expect_done(&session);
        assert_eq!(session.document().text(), COMPOSE_KEY_TARGET);
    }

    #[test]
    fn f2_moves_only_the_selected_block() {
        // The Melody's first bar, widened over lines to the Bass: Shift+↑
        // moves both lines' first bar a semitone, and nothing else.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::ExtendLines(1));
        assert_eq!(session.selection.tracks(), 1..=2);
        session.handle(Command::Move(Step::Chromatic(1)));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "line \"Melody\""),
            "line \"Melody\"  | C#5:q F5:q G#5:q F5:q | D5:h B4:h |"
        );
        assert_eq!(
            text_line(&session, "line \"Bass\""),
            "line \"Bass\"  | C#3:w | G2:w |"
        );
        assert_eq!(
            text_line(&session, "line \"Keys\""),
            "line \"Keys\"  | I:w | V:w |"
        );
        assert_eq!(
            text_line(&session, "section \"Verse\""),
            "section \"Verse\"  key C major  meter 4/4"
        );
        // Narrowed back to the Melody alone, then widened up to the Keys
        // above it.
        session.handle(Command::ExtendLines(-1));
        assert_eq!(session.selection.tracks(), 1..=1);
        session.handle(Command::ExtendLines(-1));
        assert_eq!(session.selection.tracks(), 0..=1);
        // At the top it stays.
        session.handle(Command::ExtendLines(-1));
        assert_eq!(session.selection.tracks(), 0..=1);
    }

    #[test]
    fn f2_ctrl_r_restores_the_song_as_it_was_when_f2_opened() {
        // Two edits in F2, then Ctrl+R: the song as F2 found it.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::Move(Step::Octave(1)));
        session.handle(Command::KeyBySemitones(1));
        assert_ne!(session.document().text(), COMPOSE_KEY_TARGET);
        session.handle(Command::RestoreCompose);
        expect_done(&session);
        assert_eq!(session.document().text(), COMPOSE_KEY_TARGET);
        // The restore is one edit: Ctrl+Z takes it back.
        session.handle(Command::Undo);
        assert_ne!(session.document().text(), COMPOSE_KEY_TARGET);
        // Leaving F2 keeps the edits; opening it again keeps the song as it
        // is then, so Ctrl+R now brings back that song, not the first one.
        let reopened: String = session.document().text().to_string();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SetMode(Mode::ComposeSections));
        session.handle(Command::Move(Step::Octave(-1)));
        session.handle(Command::RestoreCompose);
        assert_eq!(session.document().text(), reopened);
    }

    #[test]
    fn f2_selects_a_row_and_a_column() {
        // Alt+Home: the Melody across both bars; Ctrl+↑ moves the whole
        // line a scale step.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::SelectRow);
        assert_eq!(
            (session.selection.first_bar, session.selection.last_bar),
            (0, 1)
        );
        session.handle(Command::Move(Step::Diatonic(1)));
        expect_done(&session);
        assert_eq!(
            text_line(&session, "line \"Melody\""),
            "line \"Melody\"  | D5:q F5:q A5:q F5:q | E5:h C5:h |"
        );
        // Alt+End: the selected bars (both, still) on every line; Esc goes
        // back to one bar of one line.
        session.handle(Command::SelectColumn);
        assert_eq!(session.selection.tracks(), 0..=2);
        session.handle(Command::Cancel);
        assert_eq!(session.selection.tracks(), 0..=0);
        assert_eq!(session.selection.bar_count(), 1);
        // The block keys belong to F2.
        session.handle(Command::SetMode(Mode::SongHarmony));
        session.handle(Command::SelectRow);
        assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    }

    #[test]
    fn f2_bars_widen_either_way_and_the_bar_keys_go_round_the_section() {
        // From the second bar, Shift+← widens left; Shift+→ narrows back.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::Right);
        assert_eq!(session.selection.first_bar, 1);
        session.handle(Command::ExtendLeft);
        assert_eq!(
            (session.selection.first_bar, session.selection.last_bar),
            (0, 1)
        );
        session.handle(Command::ExtendRight);
        assert_eq!(
            (session.selection.first_bar, session.selection.last_bar),
            (1, 1)
        );
        // → from the last bar comes round to the first, in the same entry;
        // ← from the first goes round to the last.
        session.handle(Command::Right);
        assert_eq!(
            (session.selection.entry, session.selection.first_bar),
            (0, 0)
        );
        session.handle(Command::Left);
        assert_eq!(
            (session.selection.entry, session.selection.first_bar),
            (0, 1)
        );
    }

    #[test]
    fn f2_m_mutes_and_unmutes_the_blocks_tracks() {
        // M on the Melody alone, then on a block of the Melody and the Bass:
        // the Bass is not muted yet, so M mutes both; M again unmutes both.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::ToggleLineMute);
        expect_done(&session);
        assert!(session.is_track_muted("Melody"));
        session.handle(Command::ExtendLines(1));
        session.handle(Command::ToggleLineMute);
        assert!(session.is_track_muted("Melody") && session.is_track_muted("Bass"));
        session.handle(Command::ToggleLineMute);
        assert!(!session.is_track_muted("Melody") && !session.is_track_muted("Bass"));
        assert!(!session.is_track_muted("Keys"));
        // Never written to the song.
        assert_eq!(session.document().text(), COMPOSE_KEY_TARGET);
    }

    #[test]
    fn a_range_of_entries_is_selected_with_shift_and_dropped_by_a_plain_step() {
        // Entry 1 selected; Shift+click on entry 3: entries 1 to 3, and the
        // editors show entry 3, the one clicked last.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::ExtendEntriesTo(2));
        assert_eq!(session.entry_range(), 0..=2);
        assert_eq!(session.selection.entry, 2);
        // Shift+PageUp narrows from the end clicked last; F2's bar keys
        // keep the range.
        session.handle(Command::ExtendEntries(-1));
        assert_eq!(session.entry_range(), 0..=1);
        session.handle(Command::Right);
        assert_eq!(session.entry_range(), 0..=1);
        // A range can run backwards from where it started too.
        session.handle(Command::ExtendEntries(-1));
        session.handle(Command::ExtendEntries(-1));
        assert_eq!(session.entry_range(), 0..=0);
        // PageDown (a plain step) and Esc go back to one entry.
        session.handle(Command::ExtendEntriesTo(3));
        session.handle(Command::StepSection(-1));
        assert_eq!(session.entry_range(), 2..=2);
        session.handle(Command::ExtendEntriesTo(0));
        assert_eq!(session.entry_range(), 0..=2);
        session.handle(Command::Cancel);
        assert_eq!(session.entry_range(), 0..=0);
    }

    #[test]
    fn follow_leaves_a_range_of_entries_selected_and_moves_one_entry() {
        let mut session: Session = compose_key_session(0);
        session.toggle_follow();
        // Entry 1 plays; Shift+PageDown twice: entries 1 to 3 stay selected.
        session.handle(Command::ExtendEntries(1));
        session.handle(Command::ExtendEntries(1));
        session.follow_playing_entry(0);
        assert_eq!(session.entry_range(), 0..=2);
        assert_eq!(session.selection.entry, 2);
        // L loops them while the song plays on.
        session.handle(Command::ToggleLoopEntries);
        assert_eq!(session.loop_entries(), Some(0..=2));
        // Esc: one entry again, and Follow moves it to the entry playing.
        session.handle(Command::Cancel);
        session.follow_playing_entry(1);
        assert_eq!(session.entry_range(), 1..=1);
    }

    #[test]
    fn l_adds_entries_to_the_loop_and_removes_them_apart_from_the_selection() {
        // Entries 1 to 3 selected, L: they are the loop.
        let mut session: Session = compose_key_session(0);
        session.handle(Command::ExtendEntriesTo(2));
        session.handle(Command::ToggleLoopEntries);
        expect_done(&session);
        assert_eq!(session.loop_entries(), Some(0..=2));
        // Entry 2 clicked alone, to edit it: the loop stays.
        session.handle(Command::SelectCompositionEntry(1));
        assert_eq!(session.selection.entry, 1);
        assert_eq!(session.loop_entries(), Some(0..=2));
        // L on entry 2, in the loop's middle: refused, the loop stays one run.
        session.handle(Command::ToggleLoopEntries);
        assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
        assert_eq!(session.loop_entries(), Some(0..=2));
        // L on entry 3, its last: removed.
        session.handle(Command::SelectCompositionEntry(2));
        session.handle(Command::ToggleLoopEntries);
        assert_eq!(session.loop_entries(), Some(0..=1));
        // L on entry 4, past a gap: the loop grows over the gap.
        session.handle(Command::SelectCompositionEntry(3));
        session.handle(Command::ToggleLoopEntries);
        assert_eq!(session.loop_entries(), Some(0..=3));
        // Every entry selected, all in the loop: L removes the loop.
        session.handle(Command::SelectCompositionEntry(0));
        session.handle(Command::ExtendEntriesTo(3));
        session.handle(Command::ToggleLoopEntries);
        assert_eq!(session.loop_entries(), None);
        // Shift+L removes a whole loop, whichever entry is selected.
        session.handle(Command::ToggleLoopEntries);
        session.handle(Command::SelectCompositionEntry(1));
        session.handle(Command::ClearLoop);
        expect_done(&session);
        assert_eq!(session.loop_entries(), None);
    }

    #[test]
    fn follow_moves_the_selection_with_the_entry_playing_only_when_on() {
        // Follow off: entry 3 playing leaves the selection on entry 1.
        let mut session: Session = compose_key_session(0);
        assert!(!session.follow());
        session.follow_playing_entry(2);
        assert_eq!(session.selection.entry, 0);
        // Follow on: the selection moves to the entry playing.
        session.toggle_follow();
        assert!(session.follow());
        session.follow_playing_entry(2);
        assert_eq!(session.selection.entry, 2);
        // A section shown as composed is left as it is.
        session.handle(Command::ShowSectionAsComposed);
        session.follow_playing_entry(1);
        assert!(session.composed_section().is_some());
        // F again: off.
        session.toggle_follow();
        assert!(!session.follow());
    }

    #[test]
    fn f2_has_no_library() {
        let mut session: Session = compose_key_session(0);
        session.handle(Command::SwitchPane);
        assert_eq!(session.pane, Pane::Main);
        assert_eq!(session.message().unwrap().kind, MessageKind::Problem);
    }

    #[test]
    fn chords_move_by_degree_and_sections_by_key() {
        let mut session: Session = session();
        assert_eq!(session.mode, Mode::ArrangeSongSections);
        session.handle(Command::SetMode(Mode::SongHarmony));
        session.handle(Command::Move(Step::Diatonic(1)));
        expect_done(&session);
        assert_eq!(symbols(&session, 1)[0], "Dm");
        session.handle(Command::KeyBySemitones(2));
        expect_done(&session);
        // The section moved to D major with its bass: its written notes
        // move with the key, so C2 is now D2.
        assert_eq!(symbols(&session, 1)[1], "Bm");
        let text: &str = session.document().text();
        assert!(text.contains("section \"Verse\"  key D major"), "{text}");
        assert!(
            text.contains("line \"Bass\"  | D2:h A2:h | B2:q F#2:q B2:q F#2:q |"),
            "{text}"
        );
        session.handle(Command::SetMode(Mode::ArrangeSongSections));
        session.handle(Command::Repeat(1));
        expect_done(&session);
        assert!(session.document().text().contains("\"Verse\"  repeat 3"));
    }

    #[test]
    fn bass_notes_move_through_the_leads_chord_tones() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        let select = |element: usize, bar: usize| Command::SelectElement {
            entry: 1,
            bar,
            track: 1,
            element,
            pass_number: 1,
        };
        // Over the I chord (C E G), C2 up one tone is E2 ...
        session.handle(select(0, 0));
        session.handle(Command::ChordTone(1));
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(text.contains("line \"Bass\"  | E2:h G2:h |"), "{text}");
        // ... and G2 down two is C2, passing E2.
        session.handle(select(1, 0));
        session.handle(Command::ChordTone(-2));
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(text.contains("line \"Bass\"  | E2:h C2:h |"), "{text}");
        // Over ii7 (D F A C), D2 (M2) up one tone is F2 (P4).
        session.handle(select(6, 2));
        session.handle(Command::ChordTone(1));
        expect_done(&session);
        assert!(session.document().text().contains("| F2:h A2:h |"));
        // A chord moves every note it plays: the lead's I (C E G) one tone
        // up is E G C, its first inversion; one more, its second.
        let lead_select = |element: usize| Command::SelectElement {
            entry: 1,
            bar: 0,
            track: 0,
            element,
            pass_number: 1,
        };
        session.handle(lead_select(0));
        session.handle(Command::ChordTone(1));
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            // The second half note is no longer the same chord: written I:h.
            text.contains("line \"Keys\"  | I[1stInversion]:h I:h |"),
            "{text}"
        );
        session.handle(Command::ChordTone(1));
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Keys\"  | I[2ndInversion]:h I:h |"),
            "{text}"
        );
    }

    #[test]
    fn m_mutes_the_selected_line_for_this_session_only() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectTrack(1));
        let before: String = session.document().text().to_string();
        let unsaved_before: bool = session.document().has_unsaved_edits();
        session.handle(Command::ToggleLineMute);
        expect_done(&session);
        assert!(session.is_track_muted("Bass"));
        assert!(!session.is_track_muted("Keys"));
        // Not composed: the song text and its unsaved state are untouched.
        assert_eq!(session.document().text(), before);
        assert_eq!(session.document().has_unsaved_edits(), unsaved_before);
        session.handle(Command::ToggleLineMute);
        assert!(!session.is_track_muted("Bass"));
    }

    #[test]
    fn home_and_end_select_the_top_and_the_last_track() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::TrackEdge { end: true });
        assert_eq!(session.selection.track, session.timeline().tracks.len() - 1);
        session.handle(Command::TrackEdge { end: false });
        assert_eq!(session.selection.track, 0);
    }

    #[test]
    fn a_rest_on_a_midi_note_track_takes_the_leads_chord_root() {
        let text: &str = include_str!("../../../songs_canonical/composer/rest_to_midi_note.song");
        let document: SongDocument =
            SongDocument::new("rest_to_midi_note.song", text.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectElement {
            entry: 0,
            bar: 0,
            track: 1,
            element: 0,
            pass_number: 1,
        });
        session.handle(Command::ToggleRest);
        expect_done(&session);
        let text: &str = session.document().text();
        // G major's I chord: its root G, placed by the percussion clef, which
        // takes the treble positions.
        assert!(text.contains("line \"Sample\"  | G4:h. |"), "{text}");
    }

    #[test]
    fn a_rest_becomes_the_chords_root_and_back() {
        let text: &str = include_str!("../../../songs_canonical/composer/rest_to_note.song");
        let document: SongDocument =
            SongDocument::new("rest_to_note.song", text.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        let select = |track: usize, bar: usize, element: usize| Command::SelectElement {
            entry: 0,
            bar,
            track,
            element,
            pass_number: 1,
        };
        // The bass rest on beat 3 of the C bar becomes C2, a quarter
        // note, written in the rest's place.
        session.handle(select(1, 0, 1));
        session.handle(Command::ToggleRest);
        expect_done(&session);
        let text: &str = session.document().text();
        // Written as an interval: the note took the rest's place, nothing else changed.
        assert!(text.contains("line \"Bass\"  | C2:h C2:q G2:q |"), "{text}");
        // And back to a rest.
        session.handle(Command::ToggleRest);
        expect_done(&session);
        assert!(
            session
                .document()
                .text()
                .contains("line \"Bass\"  | C2:h r:q G2:q |")
        );
        // The keys rest in the G bar becomes the lead's chord there, V.
        session.handle(select(0, 1, 2));
        session.handle(Command::ToggleRest);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(text.contains("line \"Keys\"  | I:w | V:h V:h |"), "{text}");
    }

    #[test]
    fn bass_roots_keep_the_repeat_signs() {
        let text: &str =
            include_str!("../../../songs_canonical/composer/bass_roots_in_repeat.song");
        let document: SongDocument =
            SongDocument::new("bass_roots_in_repeat.song", text.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        // The bass's first note in bar 2, the first bar inside the repeat
        // signs, in each section's entry.
        let bar_two = |entry: usize| Command::SelectElement {
            entry,
            bar: 1,
            track: 1,
            element: 0,
            pass_number: 1,
        };
        // "Composed": bar 2 keeps its rhythm and plays the roots of V and
        // V7; every sign and every other bar stays as written.
        session.handle(bar_two(0));
        session.handle(Command::BassFromRoots);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains(
                "line \"Bass\"  | C2:q.>> C2:e r:h |%2 G2:q G2:q G2:q G2:q | C3:q E3:q E3:q \
                 E3:q %|% C3:q> C3:q E3:q> E3:e E3:e %|"
            ),
            "{text}"
        );
        // "Rests": bar 2 takes the rhythm of the chord changes; the signs
        // stay.
        session.handle(bar_two(1));
        session.handle(Command::BassFromRoots);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Bass\"  | r:w |%2 G2:h G2:h | r:w %|% r:w %|"),
            "{text}"
        );
    }

    #[test]
    fn b_slash_writes_bars_again_and_r_writes_them_out() {
        let text: &str = include_str!("../../../songs_canonical/composer/bar_again_edit.song");
        let document: SongDocument =
            SongDocument::new("bar_again_edit.song", text.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        let select = |track: usize, bar: usize, element: usize| Command::SelectElement {
            entry: 0,
            bar,
            track,
            element,
            pass_number: 1,
        };
        // Keys bar 2 plays bar 1 again; bar 3's `/` repeated V, so it is
        // written out to keep playing V.
        session.handle(select(0, 1, 1));
        session.handle(Command::BarAgain);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Keys\"  | I:w | % | V:w | IV:w |"),
            "{text}"
        );
        // Bar 1 has no bar before it.
        let before: String = session.document().text().to_string();
        session.handle(select(0, 0, 0));
        session.handle(Command::BarAgain);
        let message: &Message = session.message().unwrap();
        assert_eq!(message.kind, MessageKind::Problem);
        assert!(
            message.text.contains("% has no bar before it here"),
            "{}",
            message.text
        );
        assert_eq!(session.document().text(), before);
        // Bass bar 2 plays bar 1 again, and is one place to step over.
        session.handle(select(1, 1, 2));
        session.handle(Command::BarAgain);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Bass\"  | C2:h G2:h | % | G2:w | F2:w |"),
            "{text}"
        );
        session.handle(Command::Right);
        assert_eq!(session.selection.first_bar, 2);
        // A note edit on the `%` bar is refused.
        session.handle(select(1, 1, 2));
        session.handle(Command::Move(Step::Diatonic(1)));
        let message: &Message = session.message().unwrap();
        assert_eq!(message.kind, MessageKind::Problem);
        assert!(
            message
                .text
                .contains("Bar 2 plays the bar before. Press R to write it out."),
            "{}",
            message.text
        );
        // Bar 1 edited: bar 2 follows it.
        session.handle(select(1, 0, 0));
        session.handle(Command::Move(Step::Diatonic(1)));
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Bass\"  | D2:h G2:h | % | G2:w | F2:w |"),
            "{text}"
        );
        let bass: Vec<(usize, u64, Vec<String>)> = played(&session, 0, 1);
        assert_eq!(bass[2], (1, 0, vec![String::from("D2")]));
        // R on the `%` bar writes it out.
        session.handle(select(1, 1, 2));
        session.handle(Command::ToggleRest);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Bass\"  | D2:h G2:h | D2:h G2:h | G2:w | F2:w |"),
            "{text}"
        );
        // A bar of rests inserted before the keys' `%` bar: the `%` now
        // plays the rests, the bar before it.
        session.handle(select(0, 1, 1));
        session.handle(Command::InsertBar(BarInsertPlace::Beside { after: false }));
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Keys\"  | I:w | r:w | % | V:w | IV:w |"),
            "{text}"
        );
    }

    #[test]
    fn step_bar_passes_bars_again() {
        let text: &str = include_str!("../../../songs_canonical/composer/bar_again_step.song");
        let document: SongDocument =
            SongDocument::new("bar_again_step.song", text.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectElement {
            entry: 0,
            bar: 0,
            track: 1,
            element: 0,
            pass_number: 1,
        });
        // Bars 2 and 3 are `%`; bar 4's F2 is element 12 of the line, while
        // the bass has 7 places. Each step reaches the next bar, and the
        // last steps round to bar 1.
        let mut reached: Vec<usize> = Vec::new();
        for _ in 0..4 {
            session.handle(Command::StepBar(1));
            reached.push(session.selection.first_bar);
        }
        assert_eq!(reached, vec![1, 2, 3, 0]);
    }

    #[test]
    fn library_and_conversion_keep_the_repeat_signs() {
        let new_session = || -> Session {
            let text: &str =
                include_str!("../../../songs_canonical/composer/library_in_repeat.song");
            let document: SongDocument =
                SongDocument::new("library_in_repeat.song", text.to_string()).unwrap();
            let libraries: Libraries =
                Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
            let mut session: Session = Session::new(document, libraries);
            session.handle(Command::SetMode(Mode::SectionEditor));
            session
        };
        let select = |track: usize, bar: usize| Command::SelectElement {
            entry: 0,
            bar,
            track,
            element: 0,
            pass_number: 1,
        };
        // The whole-note pulse on the bass's bar 2: it plays the bar's first
        // note, G2, and every sign stays.
        let mut session: Session = new_session();
        session.handle(select(1, 1));
        session.handle(Command::SwitchPane);
        session.handle(Command::Commit);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Bass\"  | C2:h G2:h |%2 G2:w> | A2:w %|% F2:h C3:h %|"),
            "{text}"
        );
        // The first progression (ii-V-I) on the keys' bar 3: ii7 in the
        // bar's own rhythm.
        let mut session: Session = new_session();
        session.handle(select(0, 2));
        session.handle(Command::SetTab(LibraryTab::Progressions));
        session.handle(Command::SwitchPane);
        session.handle(Command::Commit);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Keys\"  | I:w |%2 V:h V7:h | ii7:w %|% IV:w %|"),
            "{text}"
        );
        // The bass made sampled: its source takes the same signs; and back.
        let mut session: Session = new_session();
        session.handle(Command::SelectTrack(1));
        session.handle(Command::ConvertLineForm);
        session.handle(Command::ConvertLineForm);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains(
                "line \"Bass\"  sample_source  | C2 G2 |%2 G2 B2 D3 B2 | A2 %|% F2 C3 %|"
            ),
            "{text}"
        );
        assert!(
            text.contains("line \"Bass\"  | ?:h ?:h |%2 ?:q ?:q ?:q ?:q | ?:w %|% ?:h ?:h %|"),
            "{text}"
        );
        session.handle(Command::ConvertLineForm);
        session.handle(Command::ConvertLineForm);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains(
                "line \"Bass\"  | C2:h G2:h |%2 G2:q B2:q D3:q B2:q | A2:w %|% F2:h C3:h %|"
            ),
            "{text}"
        );
        assert!(!text.contains("sample_source"), "{text}");
    }

    #[test]
    fn the_section_editor_steps_round_its_section_and_ctrl_changes_section() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectTrack(1));
        let place = |session: &Session| (session.selection.entry, session.selection.element);
        assert_eq!(place(&session), (1, 0));
        // The verse has 12 bass notes: past the last, round to the first,
        // in the same section.
        for _ in 0..12 {
            session.handle(Command::Right);
        }
        assert_eq!(place(&session), (1, 0));
        // Left from the first: round to the last.
        session.handle(Command::Left);
        assert_eq!(place(&session), (1, 11));
        // Ctrl+Right and Ctrl+Left: the next and previous section.
        session.handle(Command::StepSection(1));
        assert_eq!(place(&session).0, 2);
        session.handle(Command::StepSection(-1));
        assert_eq!(place(&session), (1, 0));
    }

    /// What a track plays in an entry, as the staff shows it: each
    /// element's bar, place and pitches.
    fn played(session: &Session, entry: usize, track: usize) -> Vec<(usize, u64, Vec<String>)> {
        session.timeline().entries[entry]
            .bars
            .iter()
            .enumerate()
            .flat_map(|(bar_index, bar)| {
                bar.tracks[track].elements.iter().map(move |element| {
                    (
                        bar_index,
                        element.offset_ticks,
                        element.pitches.iter().map(ToString::to_string).collect(),
                    )
                })
            })
            .collect()
    }

    #[test]
    fn a_line_converts_between_coupled_and_sampled_keeping_its_notes() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectTrack(1));
        let before: Vec<(usize, u64, Vec<String>)> = played(&session, 1, 1);
        // The first press only asks.
        session.handle(Command::ConvertLineForm);
        expect_done(&session);
        assert!(
            !session
                .document()
                .text()
                .contains("\"Bass\"  sample_source")
        );
        session.handle(Command::ConvertLineForm);
        expect_done(&session);
        let text: &str = session.document().text();
        assert!(
            text.contains(
                "line \"Bass\"  sample_source  | C2 G2 | A2 E2 A2 E2 | D2 A2 | G2 D2 G2 B2 |"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "line \"Bass\"  | ?:h ?:h | ?:q ?:q ?:q ?:q | ?:h ?:h | ?:q ?:q ?:q ?:q |"
            ),
            "{text}"
        );
        assert_eq!(played(&session, 1, 1), before);
        // And back: the same notes, composed into the line again.
        session.handle(Command::ConvertLineForm);
        session.handle(Command::ConvertLineForm);
        expect_done(&session);
        assert!(
            !session
                .document()
                .text()
                .contains("\"Bass\"  sample_source")
        );
        assert_eq!(played(&session, 1, 1), before);
        // A change in the source while a note sounds cannot be coupled.
        let text: &str = include_str!("../../../songs_canonical/composer/sampled_hold.song");
        let document: SongDocument =
            SongDocument::new("sampled_hold.song", text.to_string()).unwrap();
        let libraries: Libraries =
            Libraries::read("p.library", PROGRESSIONS, "r.library", RHYTHMS).unwrap();
        let mut held: Session = Session::new(document, libraries);
        held.handle(Command::SetMode(Mode::SectionEditor));
        held.handle(Command::SelectTrack(1));
        held.handle(Command::ConvertLineForm);
        held.handle(Command::ConvertLineForm);
        assert_eq!(held.message().unwrap().kind, MessageKind::Problem);
        assert!(held.message().unwrap().text.contains("track and hold"));
    }

    #[test]
    fn a_rhythm_applied_to_a_coupled_bass_keeps_its_composed_notes() {
        let mut session: Session = session();
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SelectTrack(1));
        session.handle(Command::SwitchPane);
        // Rhythms in 4/4 come first: the whole-note pulse, then quarters.
        session.handle(Command::Down);
        session.handle(Command::Commit);
        expect_done(&session);
        // The bar held C2 and G2 as half notes; the quarters play them,
        // not the lead's root (C2) four times.
        let text: &str = session.document().text();
        assert!(
            text.contains("line \"Bass\"  | C2:q> C2:q G2:q G2:q |"),
            "{text}"
        );
    }

    #[test]
    fn the_bridge_takes_a_progression_into_its_source() {
        let mut session: Session = session();
        session.handle(Command::SelectEntry(3));
        session.handle(Command::ExtendRight);
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::SetTab(LibraryTab::Progressions));
        session.handle(Command::SwitchPane);
        session.handle(Command::Commit);
        expect_done(&session);
        assert!(
            session
                .document()
                .text()
                .contains("line \"Keys\"  sample_source  | ii7 | V7 |")
        );
    }

    #[test]
    fn a_new_section_comes_from_a_progression() {
        let mut session: Session = session();
        session.handle(Command::NewSectionFromProgression);
        expect_done(&session);
        let names: Vec<&str> = session
            .timeline()
            .entries
            .iter()
            .map(|entry| entry.section_name.as_str())
            .collect();
        assert_eq!(names[2], "ii-V-I");
        assert_eq!(symbols(&session, 2), vec!["Dm7", "G7", "CM7", "CM7"]);
    }
}

#[cfg(test)]
mod arrange_tests {
    use super::*;
    use crate::arrange_editor::{ArrangeDialog, ArrangeKey};

    const ARRANGE: &str = include_str!("../../../songs_canonical/composer/arrange_song.song");

    fn press(session: &mut Session, keys: &[ArrangeKey]) {
        for key in keys {
            session.handle(Command::Arrange(*key));
            if let Some(message) = session.message() {
                assert_eq!(message.kind, MessageKind::Done, "{}", message.text);
            }
        }
    }

    const AFTER_F1: &str =
        include_str!("../../../songs_canonical/composer/arrange_song_after_f1.song");

    /// The text after the two comment lines every canonical file starts
    /// with, which say which test reads it.
    fn without_header(text: &str) -> String {
        text.lines().skip(2).collect::<Vec<&str>>().join("\n")
    }

    /// A series of F1 keys writes exactly the expected text, which the
    /// song file's reader then plays as the text player would.
    #[test]
    fn f1_edits_write_the_song_composition() {
        use ArrangeKey::{Delete, Down, End, Enter, Left, NewSection, Plus, Right, Up};
        let document: SongDocument =
            SongDocument::new("arrange_song.song", ARRANGE.to_string()).unwrap();
        let libraries: Libraries = Libraries::read(
            "p.library",
            include_str!("../../../songs_canonical/composer/composer_progressions.library"),
            "r.library",
            include_str!("../../../songs_canonical/composer/composer_rhythms.library"),
        )
        .unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::ArrangeSongSections));
        // The start's key: G major, → D major along the major row.
        press(&mut session, &[Right, Plus, Up, Enter, Right, Enter]);
        press(&mut session, &[Down, Down, Delete]);
        // The Riff's tempo dialog: ↓ to Entry Tempo, type 112.5; ↑ to Plays,
        // ← ← to `entry`, Space; ↓ ↓ ↓ to Accept, Enter.
        press(&mut session, &[Right, Right, Enter, Down]);
        session.type_text("112.5");
        press(&mut session, &[Up, Left, Left]);
        session.type_text(" ");
        press(&mut session, &[Down, Down, Down, Enter]);
        press(
            &mut session,
            &[Down, Plus, Down, Down, Left, Left, Left, Left, Enter, End],
        );
        session.type_text(" B");
        press(&mut session, &[Enter, NewSection]);
        session.type_text("Outro");
        press(&mut session, &[Down]);
        session.type_text("-");
        // The key: Enter opens the key grid on E major, → B major, Enter.
        press(&mut session, &[Down, Down, Down, Enter, Right, Enter, Down]);
        session.type_text("80");
        press(&mut session, &[Enter]);
        assert_eq!(
            without_header(session.document().text()),
            without_header(AFTER_F1)
        );
        assert!(read_song("arrange_song_after_f1.song", AFTER_F1).is_ok());
        // Undo takes back the new section in one step.
        session.handle(Command::Undo);
        assert!(!session.document().text().contains("Outro"));
    }

    #[test]
    fn f1_takes_a_key_of_the_other_mode_with_no_copy() {
        use ArrangeKey::{Down, Enter, KeyDialog, Left, Right, Up};
        let document: SongDocument =
            SongDocument::new("arrange_song.song", ARRANGE.to_string()).unwrap();
        let libraries: Libraries = Libraries::read(
            "p.library",
            include_str!("../../../songs_canonical/composer/composer_progressions.library"),
            "r.library",
            include_str!("../../../songs_canonical/composer/composer_rhythms.library"),
        )
        .unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::ArrangeSongSections));
        // The Riff entry's key (its own A major), turned to its relative
        // minor, F# minor. The Riff is in G major; the entry plays the one
        // section in F# minor, with no copy (Song Notation, section 5).
        // Enter opens the key dialog; ↓ to Entry Key, Enter opens the grid;
        // ↓ is F# minor, below A major; Enter puts it on the line; ↓ ↓ to
        // Accept, Enter: written, and the dialog closes.
        press(
            &mut session,
            &[
                Down, Right, Right, Enter, Down, Enter, Down, Enter, Down, Down, Enter,
            ],
        );
        assert!(session.arrange().dialog.is_none());
        let text: &str = session.document().text();
        assert!(text.contains("  \"Riff\"  key F# minor\n"), "{text}");
        assert!(text.contains("section \"Riff\"  key G major"), "{text}");
        assert!(!text.contains("(F# minor)"), "no copy: {text}");
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE);
        // In one visit: the entry's key A major ← D major ↓ B minor, and
        // the Section Key G major → D major (its grid stays in major). One
        // Accept writes both, as one step to undo.
        press(
            &mut session,
            &[
                KeyDialog, Down, Enter, Left, Down, Enter, Down, Enter, Right, Enter, Down, Enter,
            ],
        );
        assert!(session.arrange().dialog.is_none());
        let text: String = session.document().text().to_string();
        assert!(text.contains("section \"Riff\"  key D major"), "{text}");
        assert!(text.contains("  \"Riff\"  key B minor\n"), "{text}");
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE, "one step to undo");
        // The Section Key in the other mode: the Intro's G major ↓ E minor
        // shows on its line; Accept moves the Intro itself to E minor, its
        // chords to E minor's on the same degrees.
        press(
            &mut session,
            &[Up, KeyDialog, Down, Down, Enter, Down, Enter],
        );
        assert_eq!(entry_key_dialog(&session).section_key, Some(key("E minor")));
        press(&mut session, &[Down, Enter]);
        assert!(session.arrange().dialog.is_none());
        let text: String = session.document().text().to_string();
        assert!(text.contains("section \"Intro\"  key E minor"), "{text}");
        assert!(text.contains("  \"Intro\"  repeat 2\n"), "{text}");
        assert!(text.contains("line \"Keys\"  | i"), "{text}");
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE);
        // The Riff entry plays its own A major; its Section Key G major ↓ E
        // minor: Accept moves the Riff to E minor, and the entry still
        // plays A major, the one section moved to it.
        press(
            &mut session,
            &[Down, KeyDialog, Down, Down, Enter, Down, Enter, Down, Enter],
        );
        assert!(session.arrange().dialog.is_none());
        let text: String = session.document().text().to_string();
        assert!(text.contains("section \"Riff\"  key E minor"), "{text}");
        assert!(text.contains("  \"Riff\"  key A major\n"), "{text}");
    }

    #[test]
    fn f1_changes_a_sections_settings_and_deletes_a_section() {
        use ArrangeKey::{Backspace, DeleteSection, Down, Enter, SectionSettings};
        let document: SongDocument =
            SongDocument::new("arrange_song.song", ARRANGE.to_string()).unwrap();
        let libraries: Libraries = Libraries::read(
            "p.library",
            include_str!("../../../songs_canonical/composer/composer_progressions.library"),
            "r.library",
            include_str!("../../../songs_canonical/composer/composer_rhythms.library"),
        )
        .unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::ArrangeSongSections));
        // The Bridge entry, row 5 (the sections list follows): its
        // section's settings, as written.
        press(&mut session, &[Down, Down, Down, Down, SectionSettings]);
        let Some(ArrangeDialog::NewSection(form)) = &session.arrange().dialog else {
            panic!("no settings form: {:?}", session.arrange().dialog);
        };
        assert_eq!(form.name.text(), "Bridge");
        assert_eq!(form.tempo.text(), "90");
        assert!(form.editing.is_some());
        // Down to the tempo, typed again.
        press(
            &mut session,
            &[Down, Down, Down, Down, Backspace, Backspace],
        );
        session.type_text("72.5");
        press(&mut session, &[Enter]);
        let text: &str = session.document().text();
        assert!(
            text.contains("  meter 3/4  key C major  tempo 72.5 beats/min\n"),
            "{text}"
        );
        // Shift+Delete asks; Enter deletes the section and its entry.
        press(&mut session, &[DeleteSection]);
        assert!(matches!(
            session.arrange().dialog,
            Some(ArrangeDialog::ConfirmDeleteSection { .. })
        ));
        press(&mut session, &[Enter]);
        let text: &str = session.document().text();
        assert!(!text.contains("Bridge"), "{text}");
    }

    fn arrange_session() -> Session {
        let document: SongDocument =
            SongDocument::new("arrange_song.song", ARRANGE.to_string()).unwrap();
        let libraries: Libraries = Libraries::read(
            "p.library",
            include_str!("../../../songs_canonical/composer/composer_progressions.library"),
            "r.library",
            include_str!("../../../songs_canonical/composer/composer_rhythms.library"),
        )
        .unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::ArrangeSongSections));
        session
    }

    /// Selects F1's row by a click on its name, which opens nothing.
    fn select_row(session: &mut Session, row: usize) {
        use crate::arrange_editor::ArrangeTarget;
        use crate::arrangement::ArrangeColumn;
        session.handle(Command::ArrangeClick {
            target: ArrangeTarget::Cell {
                row,
                column: ArrangeColumn::Name,
            },
            double: false,
        });
        assert!(session.arrange().dialog.is_none());
    }

    /// The open entry tempo dialog.
    fn entry_tempo_dialog(session: &Session) -> crate::arrange_editor::EntryTempoDialog {
        match &session.arrange().dialog {
            Some(ArrangeDialog::EntryTempo(dialog)) => dialog.clone(),
            other => panic!("no entry tempo dialog open: {other:?}"),
        }
    }

    /// The open entry key dialog.
    fn entry_key_dialog(session: &Session) -> crate::arrange_editor::EntryKeyDialog {
        match &session.arrange().dialog {
            Some(ArrangeDialog::EntryKey(dialog)) => dialog.clone(),
            other => panic!("no entry key dialog open: {other:?}"),
        }
    }

    fn key(words: &str) -> Key {
        crate::arrange_editor::key_from_words(words).unwrap()
    }

    #[test]
    fn t_and_k_on_an_entry_offer_its_choices_and_s_in_f3_opens_the_settings() {
        use crate::arrange_editor::{KeyPlays, TempoPlays};
        use ArrangeKey::{Down, Enter, Escape, KeyDialog, Left, TempoDialog};
        let mut session: Session = arrange_session();
        // The Bridge entry, the last row: T opens its tempo dialog; it
        // plays the current song tempo, 120 beats/min from the change line
        // above; its section's own tempo is 90.
        // Rows: 0 start, 1 Intro, 2 Riff, 3 change line, 4 Riff, 5 Bridge,
        // then the sections list.
        let bridge: usize = 5;
        select_row(&mut session, bridge);
        press(&mut session, &[TempoDialog]);
        let dialog = entry_tempo_dialog(&session);
        assert_eq!(dialog.plays, TempoPlays::CurrentSongTempo);
        assert_eq!(dialog.section_tempo.text(), "90");
        assert_eq!(dialog.current_song_tempo.as_deref(), Some("120 beats/min"));
        // ← to `section`, Space selects it; ↓ ↓ ↓ to Accept, Enter.
        press(&mut session, &[Left]);
        session.type_text(" ");
        press(&mut session, &[Down, Down, Down, Enter]);
        let text: &str = session.document().text();
        assert!(
            text.contains("  \"Bridge\"  use_section_tempo_default\n"),
            "{text}"
        );
        assert_eq!(
            session
                .timeline()
                .entries
                .last()
                .map(|entry| entry.milli_beats_per_minute),
            Some(90_000)
        );
        // K: the Bridge plays the current song key, E major from the change
        // line above; its section is in C major. ← to `section`, Enter.
        press(&mut session, &[KeyDialog]);
        let dialog = entry_key_dialog(&session);
        assert_eq!(dialog.plays, KeyPlays::CurrentSongKey);
        assert_eq!(dialog.section_key, Some(key("C major")));
        assert_eq!(dialog.current_song_key, Some(key("E major")));
        // ← moves to the `section` radio button, selecting nothing; Space
        // selects it. Then ↓ past Entry Key and Section Key to Accept,
        // Enter.
        press(&mut session, &[Left]);
        assert_eq!(entry_key_dialog(&session).plays, KeyPlays::CurrentSongKey);
        session.type_text(" ");
        assert_eq!(entry_key_dialog(&session).plays, KeyPlays::Section);
        press(&mut session, &[Down, Down, Down, Enter]);
        let text: &str = session.document().text();
        assert!(
            text.contains("  \"Bridge\"  use_section_key_default  use_section_tempo_default\n"),
            "{text}"
        );
        assert!(session.arrange().dialog.is_none());
        // The Intro's section has no tempo of its own: ← from
        // `current_song_tempo` passes `section` by.
        select_row(&mut session, 1);
        press(&mut session, &[TempoDialog, Left]);
        assert_eq!(entry_tempo_dialog(&session).plays_cursor, TempoPlays::Entry);
        press(&mut session, &[Escape]);
        // S in F3 opens the settings form in F1; Esc comes back to F3.
        session.handle(Command::SetMode(Mode::SectionEditor));
        session.handle(Command::AskSectionSettings);
        assert_eq!(session.mode, Mode::ArrangeSongSections);
        assert!(matches!(
            session.arrange().dialog,
            Some(ArrangeDialog::NewSection(_))
        ));
        press(&mut session, &[Escape]);
        assert_eq!(session.mode, Mode::SectionEditor);
    }

    #[test]
    fn t_on_an_entry_sets_its_tempo_and_its_sections() {
        use crate::arrange_editor::{EntryTempoRow, TempoPlays};
        use ArrangeKey::{Backspace, Down, Enter, Escape, Left, Right, TempoDialog, Up};
        let mut session: Session = arrange_session();
        // Rows: 0 start, 1 Intro, 2 Riff (key A major), 3 change line,
        // 4 Riff, 5 Bridge. The first Riff writes no tempo, and its section
        // has none.
        select_row(&mut session, 2);
        press(&mut session, &[TempoDialog]);
        let dialog = entry_tempo_dialog(&session);
        assert_eq!(dialog.plays, TempoPlays::CurrentSongTempo);
        assert_eq!(dialog.entry_tempo.text(), "");
        assert_eq!(dialog.section_tempo.text(), "");
        // ↓ to Entry Tempo, type 132; ↑ to Plays, ← ← to `entry`, Space;
        // ↓ ↓ to Section Tempo, type 110; ↓ to Accept, Enter.
        press(&mut session, &[Down]);
        session.type_text("132");
        press(&mut session, &[Up, Left, Left]);
        session.type_text(" ");
        assert_eq!(entry_tempo_dialog(&session).plays, TempoPlays::Entry);
        press(&mut session, &[Down, Down]);
        session.type_text("110");
        press(&mut session, &[Down]);
        assert_eq!(entry_tempo_dialog(&session).focus, EntryTempoRow::Accept);
        // Nothing is written before Accept.
        assert_eq!(session.document().text(), ARRANGE);
        press(&mut session, &[Enter]);
        let text: String = session.document().text().to_string();
        assert!(
            text.contains("  \"Riff\"  key A major  tempo 132 beats/min\n"),
            "{text}"
        );
        assert!(
            text.contains("section \"Riff\"  key G major\n  meter 4/4  tempo 110 beats/min\n"),
            "{text}"
        );
        assert!(session.arrange().dialog.is_none());
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE, "one step to undo");
        // `entry` with no Entry Tempo: Accept asks for one.
        select_row(&mut session, 1);
        press(&mut session, &[TempoDialog, Left, Left]);
        session.type_text(" ");
        press(&mut session, &[Down, Down, Down]);
        session.handle(Command::Arrange(Enter));
        assert_eq!(
            session.message().map(|message| message.text.as_str()),
            Some("Type Entry Tempo.")
        );
        assert!(session.arrange().dialog.is_some());
        session.handle(Command::Arrange(Escape));
        // The Bridge's Section Tempo emptied: the section has no tempo of
        // its own. ← → move between Accept and Cancel.
        select_row(&mut session, 5);
        // (The message above stays up until the next write.)
        for moved in [TempoDialog, Down, Down, Backspace, Backspace, Down, Right] {
            session.handle(Command::Arrange(moved));
        }
        assert_eq!(entry_tempo_dialog(&session).focus, EntryTempoRow::Cancel);
        session.handle(Command::Arrange(Left));
        press(&mut session, &[Enter]);
        let text: String = session.document().text().to_string();
        assert!(
            text.contains("section \"Bridge\"\n  meter 3/4  key C major\n"),
            "{text}"
        );
        // Cancel and Esc write nothing.
        let before: String = text;
        press(&mut session, &[TempoDialog, Down]);
        session.type_text("50");
        press(&mut session, &[Escape]);
        assert_eq!(session.document().text(), before, "nothing written");
    }

    #[test]
    fn k_on_an_entry_sets_what_it_plays_and_its_section_key() {
        use crate::arrange_editor::{EntryKeyRow, KeyPlays};
        use ArrangeKey::{Down, Enter, Escape, KeyDialog, Left, Right, Up};
        let mut session: Session = arrange_session();
        // Rows: 0 start, 1 Intro, 2 Riff (key A major), 3 change line,
        // 4 Riff, 5 Bridge. The first Riff plays its own A major; its
        // section is in G major; with no key line above, the current song
        // key is the section's.
        select_row(&mut session, 2);
        press(&mut session, &[KeyDialog]);
        let dialog = entry_key_dialog(&session);
        assert_eq!(dialog.plays, KeyPlays::Entry);
        assert_eq!(dialog.entry_key, Some(key("A major")));
        assert_eq!(dialog.section_key, Some(key("G major")));
        assert_eq!(dialog.current_song_key, Some(key("G major")));
        // ↓ to Entry Key, Enter opens the grid on A major; ↓ F# minor, ↑
        // back to A major (↑ again stays), → E major; Enter puts it on the
        // line. Nothing is written yet.
        press(&mut session, &[Down, Enter, Down, Up, Up, Right, Enter]);
        let dialog = entry_key_dialog(&session);
        assert_eq!(dialog.focus, EntryKeyRow::EntryKey);
        assert_eq!(dialog.entry_key, Some(key("E major")));
        assert_eq!(dialog.grid, None);
        // ↓ to the Section Key: its grid stays in major, G → D. Esc first
        // goes back to the line with nothing taken.
        press(&mut session, &[Down, Enter, Right, Escape]);
        assert_eq!(entry_key_dialog(&session).section_key, Some(key("G major")));
        press(&mut session, &[Enter, Right, Enter]);
        let dialog = entry_key_dialog(&session);
        assert_eq!(dialog.focus, EntryKeyRow::SectionKey);
        assert_eq!(dialog.section_key, Some(key("D major")));
        assert_eq!(session.document().text(), ARRANGE, "nothing written yet");
        // ↓ to Accept, Enter: both written as one step, the section's
        // notes moved with its key, down a fourth.
        session.handle(Command::Arrange(Down));
        assert_eq!(entry_key_dialog(&session).focus, EntryKeyRow::Accept);
        press(&mut session, &[Enter]);
        let text: String = session.document().text().to_string();
        assert!(text.contains("  \"Riff\"  key E major\n"), "{text}");
        assert!(text.contains("section \"Riff\"  key D major\n"), "{text}");
        assert!(
            text.contains("  line \"Bass\"  | D2:h G1:h | A1:w |\n"),
            "{text}"
        );
        assert!(session.arrange().dialog.is_none());
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE, "one step to undo");
        // Cancel, and Esc, write nothing: → → to `current_song_key`, then
        // ↓ ↓ ↓ ↓ to Cancel.
        press(
            &mut session,
            &[KeyDialog, Right, Right, Down, Down, Down, Down],
        );
        assert_eq!(entry_key_dialog(&session).focus, EntryKeyRow::Cancel);
        // ← and → move between Cancel and Accept, side by side.
        press(&mut session, &[Left]);
        assert_eq!(entry_key_dialog(&session).focus, EntryKeyRow::Accept);
        press(&mut session, &[Right]);
        assert_eq!(entry_key_dialog(&session).focus, EntryKeyRow::Cancel);
        press(&mut session, &[Enter]);
        assert!(session.arrange().dialog.is_none());
        press(&mut session, &[KeyDialog, Right, Right, Escape]);
        assert!(session.arrange().dialog.is_none());
        assert_eq!(session.document().text(), ARRANGE, "nothing written");
        // Accepted, `current_song_key` (→ → to it, Space selects it): the
        // entry's own key goes, `use_song_key` is written, and the Riff
        // plays the song's starting key, G major (no key line is above it).
        press(&mut session, &[KeyDialog, Right, Right]);
        session.type_text(" ");
        press(&mut session, &[Down, Down, Down]);
        let dialog = entry_key_dialog(&session);
        assert_eq!(dialog.plays, KeyPlays::CurrentSongKey);
        assert_eq!(dialog.current_song_key, Some(key("G major")));
        press(&mut session, &[Enter]);
        assert!(
            session
                .document()
                .text()
                .contains("  \"Intro\"  repeat 2\n  \"Riff\"  use_song_key\n"),
            "{}",
            session.document().text()
        );
        assert_eq!(
            session.timeline().entries[1].key.map(|key| key.to_string()),
            Some(String::from("G major"))
        );
        // Up from Plays stays there; the Entry Key is none selected.
        press(&mut session, &[KeyDialog, Up]);
        let dialog = entry_key_dialog(&session);
        assert_eq!(dialog.grid, None);
        assert_eq!(dialog.entry_key, None, "None selected");
        // `entry` selected with no entry key: Accept asks for one.
        press(&mut session, &[Left, Left]);
        session.type_text(" ");
        press(&mut session, &[Down, Down, Down]);
        assert_eq!(entry_key_dialog(&session).plays, KeyPlays::Entry);
        session.handle(Command::Arrange(Enter));
        assert_eq!(
            session.message().map(|message| message.text.as_str()),
            Some("Select Entry Key.")
        );
        assert!(session.arrange().dialog.is_some());
        session.handle(Command::Arrange(Escape));
    }

    #[test]
    fn a_new_section_starts_with_the_empty_bars_asked_for() {
        use ArrangeKey::{Backspace, Down, Enter, NewSection};
        let mut session: Session = arrange_session();
        // N on the Bridge entry: a name, ↓ past the meter and the meters in
        // turn to Bars, 4 for 1, Enter: the section is written with four
        // bars of rest in 4/4.
        select_row(&mut session, 5);
        press(&mut session, &[NewSection]);
        session.type_text("Outro");
        press(&mut session, &[Down, Down, Down, Backspace]);
        session.type_text("4");
        press(&mut session, &[Enter]);
        let text: &str = session.document().text();
        assert!(
            text.contains("  line \"Keys\"  | r:w | r:w | r:w | r:w |"),
            "{text}"
        );
    }

    #[test]
    fn a_new_section_takes_a_meter_pattern() {
        use ArrangeKey::{Backspace, Down, Enter, NewSection};
        let mut session: Session = arrange_session();
        // 4/4, then 3/4 typed in turn, three bars: the bars alternate.
        select_row(&mut session, 5);
        press(&mut session, &[NewSection]);
        session.type_text("Waltz");
        press(&mut session, &[Down, Down]);
        session.type_text("3/4");
        press(&mut session, &[Down, Backspace]);
        session.type_text("3");
        press(&mut session, &[Enter]);
        let text: &str = session.document().text();
        assert!(text.contains("  meter 4/4 3/4  key"), "{text}");
        assert!(
            text.contains("  line \"Keys\"  | r:w | r:h. | r:w |"),
            "{text}"
        );
        // A word that is not a meter is refused, and the form stays open.
        select_row(&mut session, 5);
        press(&mut session, &[NewSection]);
        session.type_text("Odd");
        press(&mut session, &[Down, Down]);
        session.type_text("3");
        session.handle(Command::Arrange(Enter));
        assert!(session.arrange().dialog.is_some());
        assert!(!session.document().text().contains("Odd"));
    }

    #[test]
    fn the_sections_list_follows_the_composition() {
        use crate::arrange_editor::{ArrangeTarget, FormField, KeyChoice};
        use crate::arrangement::{ArrangeColumn, ArrangeRow};
        use ArrangeKey::{
            AddEntry, Delete, DeleteSection, Down, Enter, Escape, KeyDialog, Left, Right,
            SectionSettings, Up,
        };
        let mut session: Session = arrange_session();
        // Rows: 0 start, 1 Intro, 2 Riff, 3 change line, 4 Riff, 5 Bridge;
        // then the sections: 6 Intro, 7 Riff, 8 Bridge.
        let rows: Vec<ArrangeRow> = session.arrange_rows();
        let ArrangeRow::Section(riff) = &rows[7] else {
            panic!("row 7 is not a section: {:?}", rows[7]);
        };
        assert_eq!(riff.section_name, "Riff");
        assert_eq!(riff.key_words.as_deref(), Some("G major"));
        assert_eq!(riff.entry_count, 2);
        assert_eq!(riff.bar_count, Some(2));
        // Enter on a section's Key opens its settings form on the key; K
        // does the same; S opens it on the name.
        session.handle(Command::ArrangeClick {
            target: ArrangeTarget::Cell {
                row: 7,
                column: ArrangeColumn::Key,
            },
            double: false,
        });
        let form_field = |session: &Session| match &session.arrange().dialog {
            Some(ArrangeDialog::NewSection(form)) => form.field,
            other => panic!("no settings form: {other:?}"),
        };
        assert_eq!(form_field(&session), FormField::Key);
        press(&mut session, &[Escape, KeyDialog]);
        assert_eq!(form_field(&session), FormField::Key);
        press(&mut session, &[Escape, SectionSettings]);
        assert_eq!(form_field(&session), FormField::Name);
        // ↓ reaches Accept, then Cancel; ← back to Accept.
        press(&mut session, &[Down, Down, Down, Down, Down, Down]);
        assert_eq!(form_field(&session), FormField::Accept);
        press(&mut session, &[Down]);
        assert_eq!(form_field(&session), FormField::Cancel);
        press(&mut session, &[Left]);
        assert_eq!(form_field(&session), FormField::Accept);
        // The Key field opens the key grid: G major ↓ E minor, Enter puts it
        // in the field; Esc then closes the form with nothing written.
        press(&mut session, &[Up, Up, Up, Enter, Down, Enter]);
        match &session.arrange().dialog {
            Some(ArrangeDialog::NewSection(form)) => {
                assert_eq!(form.key.map(KeyChoice::key), Some(key("E minor")));
                assert_eq!(form.grid, None);
            }
            other => panic!("no settings form: {other:?}"),
        }
        press(&mut session, &[Escape]);
        assert_eq!(session.document().text(), ARRANGE, "nothing written");
        // E from the list adds the entry at the end of the song.
        press(&mut session, &[AddEntry, Down, Enter]);
        let text: String = session.document().text().to_string();
        assert!(
            text.contains("  \"Bridge\"\n  \"Intro\"\nsong_composition_close"),
            "{text}"
        );
        session.handle(Command::Undo);
        // Delete on a section row deletes nothing and says to use
        // Shift+Delete, which asks; → to Cancel, Enter keeps it.
        select_row(&mut session, 8);
        session.handle(Command::Arrange(Delete));
        assert_eq!(
            session.message().map(|message| message.text.as_str()),
            Some("Shift+Delete deletes a section.")
        );
        assert!(session.arrange().dialog.is_none());
        for step in [DeleteSection, Right] {
            session.handle(Command::Arrange(step));
        }
        assert!(matches!(
            session.arrange().dialog,
            Some(ArrangeDialog::ConfirmDeleteSection {
                button: crate::arrange_editor::DeleteButton::Cancel,
                ..
            })
        ));
        // (The Shift+Delete message stays up until the next write.)
        session.handle(Command::Arrange(Enter));
        assert!(session.arrange().dialog.is_none());
        assert!(session.document().text().contains("Bridge"), "kept");
        // Delete again, ← back to Delete, Enter: the section and its
        // entries go.
        for step in [DeleteSection, Right, Left] {
            session.handle(Command::Arrange(step));
        }
        press(&mut session, &[Enter]);
        assert!(!session.document().text().contains("Bridge"));
    }

    #[test]
    fn a_section_row_copies_and_moves_its_section() {
        use ArrangeKey::{Duplicate, Enter, MoveRowDown, MoveRowUp};
        let mut session: Session = arrange_session();
        // The sections list: 6 Intro, 7 Riff, 8 Bridge. Alt+↓ on the Riff:
        // it goes after the Bridge, and the cursor with it.
        select_row(&mut session, 7);
        press(&mut session, &[MoveRowDown]);
        let text: String = session.document().text().to_string();
        let riff: usize = text.find("section \"Riff\"").unwrap();
        let bridge: usize = text.find("section \"Bridge\"").unwrap();
        assert!(bridge < riff, "{text}");
        assert_eq!(session.arrange().row, 8);
        // Alt+↑ brings it back where it was.
        press(&mut session, &[MoveRowUp]);
        assert_eq!(session.document().text(), ARRANGE);
        // D on the Riff asks a name, "Riff copy"; Enter writes the copy
        // just after it, with no entry playing it. (Alt+↑ left the cursor
        // on the Riff.)
        assert_eq!(session.arrange().row, 7);
        press(&mut session, &[Duplicate]);
        assert!(matches!(
            session.arrange().dialog,
            Some(ArrangeDialog::CopySection { .. })
        ));
        press(&mut session, &[Enter]);
        let text: String = session.document().text().to_string();
        assert!(
            text.contains(
                "  line \"Bass\"  | G2:h C2:h | D2:w |\n\nsection \"Riff copy\"  key G major\n"
            ),
            "{text}"
        );
        assert!(!text.contains("  \"Riff copy\""), "no entry plays it");
    }

    #[test]
    fn e_adds_an_entry_or_a_key_and_tempo_change() {
        use ArrangeKey::{AddEntry, Down, Enter, Right, Up};
        let mut session: Session = arrange_session();
        // Rows: 0 start, 1 Intro, 2 Riff (key A major), 3 change line,
        // 4 Riff, 5 Bridge. On the first Riff, E lists the change first,
        // then the sections: ↓ to Intro, Enter adds it after the Riff.
        select_row(&mut session, 2);
        press(&mut session, &[AddEntry, Down, Enter]);
        let text: String = session.document().text().to_string();
        assert!(
            text.contains("  \"Riff\"  key A major\n  \"Intro\"\n"),
            "{text}"
        );
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE);
        // An empty change line is refused.
        select_row(&mut session, 2);
        press(&mut session, &[AddEntry, Enter, Down, Down]);
        session.handle(Command::Arrange(Enter));
        assert_eq!(
            session.message().map(|message| message.text.as_str()),
            Some("Choose a key or type a tempo.")
        );
        // ↑ ↑ back to Key: Enter opens the grid on A major, → E major,
        // Enter; ↓ to Tempo: 132; ↓ to Accept, Enter: the line goes after
        // the Riff. (The refusal's message stays up until the write.)
        for step in [Up, Up, Enter, Right, Enter, Down] {
            session.handle(Command::Arrange(step));
        }
        session.type_text("132");
        session.handle(Command::Arrange(Down));
        press(&mut session, &[Enter]);
        let text: String = session.document().text().to_string();
        assert!(
            text.contains("  \"Riff\"  key A major\n  key E major  tempo 132 beats/min\n"),
            "{text}"
        );
        assert!(session.arrange().dialog.is_none());
    }

    #[test]
    fn shift_delete_in_another_mode_asks_in_f1() {
        let document: SongDocument =
            SongDocument::new("arrange_song.song", ARRANGE.to_string()).unwrap();
        let libraries: Libraries = Libraries::read(
            "p.library",
            include_str!("../../../songs_canonical/composer/composer_progressions.library"),
            "r.library",
            include_str!("../../../songs_canonical/composer/composer_rhythms.library"),
        )
        .unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::SectionEditor));
        let before: String = session.document().text().to_string();
        session.handle(Command::AskDeleteSection);
        assert_eq!(session.mode, Mode::ArrangeSongSections);
        assert!(matches!(
            session.arrange().dialog,
            Some(ArrangeDialog::ConfirmDeleteSection { .. })
        ));
        assert_eq!(session.document().text(), before, "nothing deleted yet");
        // Cancelled: nothing deleted, and back in the Section Editor.
        session.handle(Command::Arrange(ArrangeKey::Escape));
        assert_eq!(session.document().text(), before);
        assert_eq!(session.mode, Mode::SectionEditor);
        // Done: the section is gone, and F1 shows it.
        session.handle(Command::AskDeleteSection);
        session.handle(Command::Arrange(ArrangeKey::Enter));
        assert_ne!(session.document().text(), before);
        assert_eq!(session.mode, Mode::ArrangeSongSections);
    }

    #[test]
    fn f1_refuses_what_the_notation_does_not_allow() {
        use ArrangeKey::{Delete, Down, Enter, Right};
        let document: SongDocument =
            SongDocument::new("arrange_song.song", ARRANGE.to_string()).unwrap();
        let libraries: Libraries = Libraries::read(
            "p.library",
            include_str!("../../../songs_canonical/composer/composer_progressions.library"),
            "r.library",
            include_str!("../../../songs_canonical/composer/composer_rhythms.library"),
        )
        .unwrap();
        let mut session: Session = Session::new(document, libraries);
        session.handle(Command::SetMode(Mode::ArrangeSongSections));
        let problem = |session: &Session| {
            session
                .message()
                .is_some_and(|message| message.kind == MessageKind::Problem)
        };
        // The Riff has music in 4/4: the picker opens, since 4/4 may be
        // drawn as C, but another meter is refused.
        session.handle(Command::Arrange(Down));
        for _ in 0..3 {
            session.handle(Command::Arrange(Right));
        }
        session.handle(Command::Arrange(Enter));
        assert!(session.arrange_has_dialog());
        session.handle(Command::Arrange(ArrangeKey::Up));
        session.handle(Command::Arrange(Enter));
        assert!(problem(&session));
        assert_eq!(session.document().text(), ARRANGE);
        if session.arrange_has_dialog() {
            session.handle(Command::Arrange(ArrangeKey::Escape));
        }
        // C, drawn as a sign, plays the same 4/4: it is written.
        session.handle(Command::Arrange(Enter));
        session.handle(Command::ArrangeClick {
            target: crate::arrange_editor::ArrangeTarget::MeterPreset {
                pulses_per_bar: 4,
                pulses_per_whole_note: 4,
                sign: vocabulary::time_signature::MeterSign::Common,
            },
            double: false,
        });
        assert!(
            session.document().text().contains("meter C\n")
                || session.document().text().contains("meter C "),
            "{}",
            session.document().text()
        );
        session.handle(Command::Undo);
        assert_eq!(session.document().text(), ARRANGE);
        // The Intro writes no key of its own, so there is none to clear.
        session.handle(Command::Arrange(ArrangeKey::Up));
        session.handle(Command::Arrange(ArrangeKey::Left));
        session.handle(Command::Arrange(Delete));
        assert!(problem(&session));
        assert_eq!(session.document().text(), ARRANGE);
    }
}
