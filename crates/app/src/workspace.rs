//! Everything that exists only while a song is open: the editing session,
//! the song file (saved, and watched for changes made in another editor),
//! the studio, and the sending thread that plays the song through the
//! studio's ports. The window holds one when a song is open and none
//! otherwise.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use composer::session::{Command, MessageKind, Session};
use composer::settings_view::{SettingsCommand, SettingsSnapshot};
use composer::song_settings::{
    StudioChange, TrackType, all_type_options, apply, set_title, studio_after,
};
use composer::studio_settings::{StudioEdit, StudioNeeds, apply_studio_edit, needs_of};
use composer::timeline::{EntryView, Timeline};
use player::schedule::{ScheduledEvent, schedule};
use player::song_plan::{PlanError, SongPlan, TempoChange, plan_song};
use player::studio_configuration::StudioConfiguration;
use render::screen::PlayView;
use sender::play_request::{ChangedEvents, LoopChange, PlayRequest};
use sender::player::Player;
use song_text::studio_file::parse_studio;
use song_text::studio_writer::write_studio;
use song_text::text_line::leading_comments;
use vocabulary::midi_values::MidiChannel;
use vocabulary::phrase_cue::OutputPortName;
use vocabulary::score_length::ScoreLength;
use vocabulary::song::{Song, TrackKind};
use vocabulary::tempo::Tempo;

use crate::song_files::{LoadedSong, SongFile, short_name, studio_path_beside};

/// How often the song file is looked at for changes made elsewhere.
const FILE_CHECK_INTERVAL: Duration = Duration::from_secs(1);

pub struct Workspace {
    pub session: Session,
    pub song_file: SongFile,
    studio: Option<StudioConfiguration>,
    studio_path: Option<PathBuf>,
    /// Looks for changes made to the studio file elsewhere (the tuning
    /// script writes it while the program is open).
    studio_watch: Option<SongFile>,
    /// The studio file's text as last read or written; its top comment
    /// block is kept when the studio is written.
    studio_text: String,
    /// The studio was changed by a track rename or removal and is not yet
    /// written.
    studio_dirty: bool,
    player: Option<Player>,
    /// Ticks from the song's start to where the last play started; `None`
    /// before the first play.
    play_start_ticks: Option<u64>,
    /// The play now going is the loop marked with L, so a change to the
    /// loop starts it again.
    playing_loop: bool,
    /// When each position of the song now playing falls: an edit that
    /// keeps it is handed to the player at once (`play_edit_live`).
    playing_time_map: Option<TimeMap>,
    /// About the MIDI output, for the header.
    output_status: String,
    last_file_check: Instant,
    /// The number of the last message written to the terminal.
    last_logged_message_number: u64,
}

impl Workspace {
    /// Opens the studio's MIDI output ports (when there is a studio) and
    /// keeps the song ready to edit. A port that will not open turns
    /// playing off and says so; the song still opens.
    #[must_use]
    pub fn open(loaded: LoadedSong) -> Workspace {
        let (player, output_status): (Option<Player>, String) = match (
            &loaded.studio,
            &loaded.studio_path,
        ) {
            // A new song's studio has no ports until Song settings adds them.
            (Some(studio), Some(_)) if studio.port_names().is_empty() => (
                None,
                String::from("The studio has no ports: playing is off"),
            ),
            (Some(studio), Some(path)) => match Player::start(studio.port_names().to_vec()) {
                Ok(player) => {
                    println!(
                        "MIDI output ports for {} (connect them with the MIDI router or aconnect):",
                        short_name(path)
                    );
                    for port in player.ports() {
                        println!("  {port}");
                    }
                    let status: String =
                        format!("{} ports open ({})", player.ports().len(), short_name(path));
                    (Some(player), status)
                }
                Err(problem) => {
                    eprintln!("{problem}");
                    (
                        None,
                        String::from("MIDI output did not open: see the terminal"),
                    )
                }
            },
            _ => (None, String::from("No studio file: playing is off")),
        };
        Workspace {
            session: loaded.session,
            song_file: loaded.song_file,
            studio: loaded.studio,
            studio_watch: loaded
                .studio_path
                .clone()
                .map(|path| SongFile::watching(path, "studio file")),
            studio_path: loaded.studio_path,
            studio_text: loaded.studio_text.unwrap_or_default(),
            studio_dirty: false,
            player,
            play_start_ticks: None,
            playing_loop: false,
            playing_time_map: None,
            output_status,
            last_file_check: Instant::now(),
            last_logged_message_number: 0,
        }
    }

    /// Edits not in the files yet, a bar held over full in the editor
    /// included, so quitting or opening another song asks first.
    #[must_use]
    pub fn has_unsaved_edits(&self) -> bool {
        self.session.document().has_unsaved_edits()
            || self.studio_dirty
            || self.session.held().is_some()
    }

    /// Carries out a change from the song settings dialog. A track renamed
    /// or removed is renamed or removed in the studio too, so the studio
    /// still names the song's tracks; the studio file is written with the
    /// song.
    pub fn apply_settings(&mut self, command: SettingsCommand) {
        let command: SettingsCommand = match command {
            SettingsCommand::Studio(edit) => {
                self.apply_studio_edit(&edit);
                return;
            }
            SettingsCommand::CreateStudio => {
                self.create_studio();
                return;
            }
            song_command => song_command,
        };
        let Some(change) = apply(&mut self.session, command) else {
            return;
        };
        let Some(studio) = &self.studio else {
            return;
        };
        match studio_after(studio, &change) {
            Ok(changed) => {
                self.studio = Some(changed);
                self.studio_dirty = true;
                let what: String = match change {
                    StudioChange::Rename { old_name, new_name } => {
                        format!("Track {old_name} renamed to {new_name}, in the studio too.")
                    }
                    StudioChange::Remove { track_name } => {
                        format!("Track {track_name} deleted, from the studio too.")
                    }
                };
                self.session.say(MessageKind::Done, what);
            }
            Err(problem) => self.session.say(
                MessageKind::Problem,
                format!("The studio could not follow the change: {problem}"),
            ),
        }
    }

    /// The song text and the studio text as they are now, unsaved edits
    /// included, for saving them under a new name: the song's title becomes
    /// `title`, the new song file's name.
    ///
    /// # Errors
    ///
    /// When the title cannot be written, or the studio cannot be written as
    /// text.
    pub fn texts_for_save_as(&self, title: &str) -> Result<(String, Option<String>), String> {
        let studio_text: Option<String> = match &self.studio {
            Some(studio) => Some(write_studio(studio, leading_comments(&self.studio_text))?),
            None => None,
        };
        let document = self.session.document();
        let song_text: String = set_title(document.text(), document.source(), title)?;
        Ok((song_text, studio_text))
    }

    /// What the settings dialog is made from, now.
    #[must_use]
    pub fn settings_snapshot(&self) -> SettingsSnapshot {
        let song = self.session.document().song();
        SettingsSnapshot {
            title: song.name().to_string(),
            track_names: song
                .tracks()
                .iter()
                .map(|track| track.name().to_string())
                .collect(),
            track_types: song.tracks().iter().map(TrackType::of).collect(),
            track_clefs: song
                .tracks()
                .iter()
                .map(|track| match track.kind() {
                    TrackKind::Voice { clef, .. } => Some(*clef),
                    TrackKind::ClockAndTransport => None,
                })
                .collect(),
            track_notes: song
                .tracks()
                .iter()
                .map(|track| match track.kind() {
                    TrackKind::Voice { notes, .. } => Some(*notes),
                    TrackKind::ClockAndTransport => None,
                })
                .collect(),
            type_options: all_type_options(&self.session),
            needs: self
                .studio
                .as_ref()
                .map_or_else(StudioNeeds::default, |studio| needs_of(studio, song)),
            studio: self.studio.clone(),
        }
    }

    /// A change to the studio from the dialog's studio pane. It is written
    /// with the song (Ctrl+S); a change to the ports opens the MIDI output
    /// again, since the ports are made when the output opens.
    fn apply_studio_edit(&mut self, edit: &StudioEdit) {
        let Some(studio) = &self.studio else {
            self.session.say(
                MessageKind::Problem,
                String::from("There is no studio file to change."),
            );
            return;
        };
        match apply_studio_edit(studio, edit) {
            Ok(changed) => {
                let ports_changed: bool = changed.port_names() != studio.port_names();
                self.studio = Some(changed);
                self.studio_dirty = true;
                if ports_changed {
                    self.restart_player();
                }
                self.session.say(
                    MessageKind::Done,
                    String::from("Studio changed. Ctrl+S saves it."),
                );
            }
            Err(reason) => self.session.say(MessageKind::Problem, reason),
        }
    }

    /// Starts a studio for a song that has none: named like the song, with
    /// no ports yet. The file is made when the song is saved.
    fn create_studio(&mut self) {
        if self.studio.is_some() {
            self.session.say(
                MessageKind::Problem,
                String::from("The song already has a studio."),
            );
            return;
        }
        let name: String = self.session.document().song().name().to_string();
        match StudioConfiguration::new(&name, Vec::new(), Vec::new()) {
            Ok(studio) => {
                self.studio = Some(studio);
                self.studio_path = Some(studio_path_beside(&self.song_file.path));
                self.studio_text = String::new();
                self.studio_dirty = true;
                self.restart_player();
                self.session.say(
                    MessageKind::Done,
                    String::from("Studio started. Add a port and an output for each track."),
                );
            }
            Err(problem) => self.session.say(
                MessageKind::Problem,
                format!("Cannot start a studio: {problem}"),
            ),
        }
    }

    /// Closes the MIDI output (which silences the notes) and opens it again
    /// on the studio's ports.
    fn restart_player(&mut self) {
        self.player = None;
        let Some(studio) = &self.studio else {
            return;
        };
        if studio.port_names().is_empty() {
            self.output_status = String::from("The studio has no ports: playing is off");
            return;
        }
        match Player::start(studio.port_names().to_vec()) {
            Ok(player) => {
                self.output_status =
                    format!("{} ports open (studio changed)", player.ports().len());
                self.player = Some(player);
            }
            Err(problem) => {
                eprintln!("{problem}");
                self.output_status = String::from("MIDI output did not open: see the terminal");
            }
        }
    }

    /// The studio file changed elsewhere: take it up when nothing here is
    /// unsaved, else say which wins.
    fn check_studio_file(&mut self) {
        let Some(watch) = self.studio_watch.as_mut() else {
            return;
        };
        let name: String = short_name(&watch.path);
        let text: String = match watch.changed_text() {
            Ok(Some(text)) if text != self.studio_text => text,
            Ok(_) => return,
            Err(problem) => {
                self.session.say(MessageKind::Problem, problem);
                return;
            }
        };
        if self.studio_dirty {
            self.session.say(
                MessageKind::Problem,
                format!(
                    "{name} changed outside, but there are unsaved studio edits here. Ctrl+S keeps these and replaces the file's changes."
                ),
            );
            return;
        }
        match parse_studio(&name, &text) {
            Ok(changed) => {
                let ports_changed: bool = self
                    .studio
                    .as_ref()
                    .is_none_or(|old| old.port_names() != changed.port_names());
                self.studio = Some(changed);
                self.studio_text = text;
                if ports_changed {
                    self.restart_player();
                }
                self.session.say(
                    MessageKind::Done,
                    format!("{name} changed outside: reloaded."),
                );
            }
            Err(errors) => {
                let first: String = errors.first().map_or_else(String::new, |error| {
                    format!("line {}: {}", error.line_number(), error.message())
                });
                self.session.say(
                    MessageKind::Problem,
                    format!("{name} changed outside but does not read ({first}). The earlier studio stays."),
                );
            }
        }
    }

    fn save_studio(&mut self) -> Result<(), String> {
        let (Some(studio), Some(path)) = (&self.studio, &self.studio_path) else {
            return Ok(());
        };
        let text: String = write_studio(studio, leading_comments(&self.studio_text))?;
        // Written through the watch, so the write is not taken for a change
        // made elsewhere.
        let mut watch: SongFile = self
            .studio_watch
            .take()
            .unwrap_or_else(|| SongFile::watching(path.clone(), "studio file"));
        let written: Result<(), String> = watch.save(&text);
        self.studio_watch = Some(watch);
        written?;
        self.studio_text = text;
        self.studio_dirty = false;
        Ok(())
    }

    /// What the screen shows of the player.
    #[must_use]
    pub fn play_view(&self) -> PlayView {
        match &self.player {
            Some(player) => PlayView {
                playing: player.playing(),
                looping: player.looping(),
                position_ticks: player.position_ticks(),
                start_ticks: self.play_start_ticks,
                status: self.output_status.clone(),
            },
            None => PlayView {
                playing: false,
                looping: false,
                position_ticks: None,
                start_ticks: None,
                status: self.output_status.clone(),
            },
        }
    }

    pub fn handle(&mut self, command: Command) {
        let song_before: String = self.playing_song_text();
        self.session.handle(command);
        // An edit while the song plays is heard at once when it keeps the
        // song's length and tempo.
        if self.playing_song_text() != song_before {
            self.play_edit_live();
        }
        // M in F2 or F3 while the song plays mutes or unmutes at once.
        if command == Command::ToggleLineMute
            && let Some(player) = &self.player
            && player.playing()
            && let Err(problem) = player.set_muted(self.session.muted_tracks().clone())
        {
            self.session.say(MessageKind::Problem, problem);
        }
        // Copied notes go to the system clipboard as song text too.
        if let Some(text) = self.session.take_clipboard_text()
            && let Err(problem) = crate::clipboard::copy(&text)
        {
            self.session.say(MessageKind::Problem, problem);
        }
        // A save that waited for a held bar to be settled.
        if self.session.take_save_request() {
            self.save();
        }
    }

    pub fn save(&mut self) {
        // A bar held over full is asked about first; the save waits.
        if !self.session.request_save() {
            return;
        }
        let text: String = self.session.document().text().to_string();
        match self.song_file.save(&text) {
            Ok(()) => {
                self.session.mark_saved();
                let mut saved: String = short_name(&self.song_file.path);
                if self.studio_dirty {
                    match self.save_studio() {
                        Ok(()) => {
                            if let Some(path) = &self.studio_path {
                                saved = format!("{saved} and {}", short_name(path));
                            }
                        }
                        Err(problem) => {
                            self.session.say(MessageKind::Problem, problem);
                            return;
                        }
                    }
                }
                self.session
                    .say(MessageKind::Done, format!("Saved {saved}."));
            }
            Err(problem) => self.session.say(MessageKind::Problem, problem),
        }
    }

    /// Writes a new problem message to the terminal too, so it can be
    /// copied whole; the message line may cut it short. Once per frame
    /// catches every message, since each key or click is followed by one.
    pub fn log_new_problem(&mut self) {
        if let Some(message) = self.session.message()
            && message.number > self.last_logged_message_number
        {
            self.last_logged_message_number = message.number;
            if message.kind == MessageKind::Problem {
                println!("Problem: {}", message.text);
            }
        }
    }

    /// Between frames: the sending thread's problems, and the song file.
    pub fn housekeeping(&mut self) {
        // Follow on: the selected entry moves with the entry playing.
        if self.session.follow()
            && let Some(player) = &self.player
            && player.playing()
            && let Some(position_ticks) = player.position_ticks()
            && let Some(place) = self.session.composition().place_at(position_ticks)
        {
            self.session.follow_playing_entry(place.entry_index);
        }
        if let Some(player) = &self.player
            && let Some(problem) = player.next_problem()
        {
            self.session
                .say(MessageKind::Problem, format!("MIDI output: {problem}"));
        }
        if let Some(player) = &self.player
            && let Some(report) = player.next_report()
        {
            // Every play is reported in the terminal; a late event is also
            // a problem on the screen, so it is not missed.
            println!("{}", report.summary());
            if report.late_events > 0 {
                self.session.say(MessageKind::Problem, report.summary());
            }
        }
        if self.last_file_check.elapsed() < FILE_CHECK_INTERVAL {
            return;
        }
        self.last_file_check = Instant::now();
        self.check_studio_file();
        match self.song_file.changed_text() {
            Ok(Some(text)) if text != self.session.document().text() => {
                if self.session.document().has_unsaved_edits() {
                    self.session.say(
                        MessageKind::Problem,
                        String::from("The song file changed outside, but there are unsaved edits here. Ctrl+S keeps these; Ctrl+Z back to the saved version, then the file's changes load."),
                    );
                } else {
                    self.session.reload(text);
                    self.session.say_if_repeat_signs_differ();
                }
            }
            Ok(_) => {}
            Err(problem) => self.session.say(MessageKind::Problem, problem),
        }
    }

    /// L: the selected entries added to the loop or removed from it. A loop
    /// that plays goes on from where it is and comes round at the loop as
    /// changed; once the loop is gone, the play goes on to the end of the
    /// song.
    pub fn toggle_loop(&mut self) {
        let before: Option<std::ops::RangeInclusive<usize>> = self.session.loop_entries();
        self.session.handle(Command::ToggleLoopEntries);
        let after: Option<std::ops::RangeInclusive<usize>> = self.session.loop_entries();
        if after == before || !self.loop_playing() {
            return;
        }
        match after {
            Some(entries) => self.change_playing_loop(&entries),
            None => self.end_playing_loop(),
        }
    }

    /// The loop that plays now loops `entries`: the play goes on, without
    /// a break, and comes round to the first of them at the end of the
    /// last. When the entry playing has been taken out of the loop, it
    /// plays to its end first.
    fn change_playing_loop(&mut self, entries: &std::ops::RangeInclusive<usize>) {
        let timeline: &Timeline = self.session.composition();
        let (Some(first), Some(last)) = (
            timeline.entries.get(*entries.start()),
            timeline.entries.get(*entries.end()),
        ) else {
            return;
        };
        // An entry that plays 0 times takes no time: a loop of such entries
        // has no length to go round, so the song plays on instead.
        if timeline.entries[entries.clone()]
            .iter()
            .all(|entry: &EntryView| entry.muted)
        {
            self.end_playing_loop();
            return;
        }
        let change: LoopChange = LoopChange {
            start_ticks: first.start_ticks,
            end_ticks: last.start_ticks + last.length_ticks(),
            entry_ends_ticks: timeline
                .entries
                .iter()
                .map(|entry: &EntryView| entry.start_ticks + entry.length_ticks())
                .collect(),
        };
        let start_ticks: u64 = change.start_ticks;
        let text: String = if entries.start() == entries.end() {
            format!(
                "Loop: entry {}. It plays on and comes round there; Space stops it.",
                entries.start() + 1
            )
        } else {
            format!(
                "Loop: entries {} to {}. It plays on and comes round there; Space stops it.",
                entries.start() + 1,
                entries.end() + 1
            )
        };
        let Some(player) = &self.player else {
            return;
        };
        match player.change_loop(change) {
            Ok(()) => {
                self.play_start_ticks = Some(start_ticks);
                self.session.say(MessageKind::Done, text);
            }
            Err(problem) => self.session.say(MessageKind::Problem, problem),
        }
    }

    /// Shift+L: the whole loop removed; a loop that plays goes on to the
    /// end of the song.
    pub fn clear_loop(&mut self) {
        let loop_playing: bool = self.loop_playing();
        self.session.handle(Command::ClearLoop);
        if loop_playing {
            self.end_playing_loop();
        }
    }

    /// Whether the play going on is a loop's.
    fn loop_playing(&self) -> bool {
        self.playing_loop && self.player.as_ref().is_some_and(Player::playing)
    }

    /// The loop that plays stops looping and plays on, without a break, to
    /// the end of the song; Space stops it.
    fn end_playing_loop(&mut self) {
        let Some(player) = &self.player else {
            return;
        };
        match player.end_loop() {
            Ok(()) => {
                self.playing_loop = false;
                self.session.say(
                    MessageKind::Done,
                    String::from("Loop removed. The song plays on to its end; Space stops it."),
                );
            }
            Err(problem) => self.session.say(MessageKind::Problem, problem),
        }
    }

    /// Space (or Shift+Space, `from_start`): stops a play that goes on,
    /// else starts one.
    pub fn play_or_stop(&mut self, from_start: bool) {
        let Some(player) = &self.player else {
            self.session.say(
                MessageKind::Problem,
                String::from(
                    "Playing is off: the song needs a studio file of the same name beside it.",
                ),
            );
            return;
        };
        if player.playing() {
            if let Err(problem) = player.stop() {
                self.session.say(MessageKind::Problem, problem);
            }
            return;
        }
        self.start_play(from_start);
    }

    // One play's steps, read in order: refuse, choose the stretch, plan,
    // send, and keep where the play started. A play that goes on is
    // replaced by this one.
    #[allow(clippy::too_many_lines)]
    fn start_play(&mut self, from_start: bool) {
        let Some(player) = &self.player else {
            return;
        };
        // A section whose lines' repeat signs differ is settled in F3
        // before the song plays.
        if let Some(refusal) = self.session.play_refusal() {
            self.session.say(MessageKind::Problem, refusal);
            return;
        }
        let Some(studio) = &self.studio else {
            return;
        };
        // A loop marked with L plays round and round, whichever entry the
        // editors show; else the selected entry plays on.
        let loop_entries: Option<std::ops::RangeInclusive<usize>> = if from_start {
            None
        } else {
            self.session.loop_entries()
        };
        let looping: bool = loop_entries.is_some();
        let (first_index, last_index): (usize, usize) = match loop_entries {
            Some(entries) => (*entries.start(), *entries.end()),
            // A section shown as composed plays from the first entry that
            // plays it; with none, the musician is told to add one.
            None => match self.session.entry_to_play(from_start) {
                Ok(entry_index) => (entry_index, entry_index),
                Err(problem) => {
                    self.session
                        .say(MessageKind::Problem, format!("{problem}."));
                    return;
                }
            },
        };
        let timeline = self.session.composition();
        let (Some(entry), Some(last)) = (
            timeline.entries.get(first_index),
            timeline.entries.get(last_index),
        ) else {
            return;
        };
        let all_muted: bool = timeline.entries[first_index..=last_index]
            .iter()
            .all(|entry: &EntryView| entry.muted);
        if all_muted && !from_start {
            self.session.say(
                MessageKind::Problem,
                String::from(
                    "This entry plays 0 times. In F1, press + on Plays, or pick another entry.",
                ),
            );
            return;
        }
        let (start_ticks, end_ticks): (u64, Option<u64>) = if from_start {
            (0, None)
        } else if looping {
            (
                entry.start_ticks,
                Some(last.start_ticks + last.length_ticks()),
            )
        } else {
            (entry.start_ticks, None)
        };
        let what: String = describe_play(
            entry,
            (last_index > first_index).then_some(last),
            from_start,
            looping,
            self.session.preview().is_some(),
        );
        // What this window asked the sender to play, in the terminal, so a
        // play that sounds wrong can be told from one asked for wrongly.
        println!(
            "Play asked: {} from {} at tick {start_ticks}{}{}.",
            if self.session.preview().is_some() {
                "the PREVIEW"
            } else {
                "the song"
            },
            if from_start {
                String::from("the start")
            } else {
                format!("\"{}\"", entry.section_name)
            },
            end_ticks.map_or_else(String::new, |end| format!(" to tick {end}")),
            if looping { ", looping" } else { "" },
        );
        let scheduled: Result<ScheduledSong, CannotPlay> =
            scheduled_song(self.session.playing_song(), studio);
        let time_map: Option<TimeMap> = scheduled
            .as_ref()
            .ok()
            .map(|scheduled: &ScheduledSong| scheduled.time_map.clone());
        let request: Result<PlayRequest, CannotPlay> =
            scheduled.map(|scheduled: ScheduledSong| PlayRequest {
                events: scheduled.events,
                tempo: scheduled.time_map.tempo,
                tempo_changes: scheduled.time_map.tempo_changes,
                start_ticks,
                end_ticks,
                looping,
                clock_port: scheduled.clock_port,
                note_outputs: scheduled.note_outputs,
                // Tracks muted in F3 (M); M while playing changes the set
                // at once (`handle`).
                muted_tracks: self.session.muted_tracks().clone(),
            });
        match request.and_then(|request| player.play(request).map_err(CannotPlay::said)) {
            Ok(()) => {
                self.play_start_ticks = Some(start_ticks);
                self.playing_loop = looping;
                self.playing_time_map = time_map;
                self.session.say(MessageKind::Done, what);
            }
            Err(problem) => {
                self.session
                    .say_with_hints(MessageKind::Problem, problem.text, problem.detail);
            }
        }
    }

    /// The text of the song Play plays: the preview's, while one is shown,
    /// else the song's. A change in it while playing is an edit to hear.
    fn playing_song_text(&self) -> String {
        self.session.preview().map_or_else(
            || self.session.document().text().to_string(),
            |preview| preview.text.clone(),
        )
    }

    /// Hands the player the song as just edited, while it plays, when the
    /// edit kept the song's length and tempo: changed notes and chords are
    /// heard from their next start. An edit that moves bars or changes the
    /// tempo is heard from the next Play, and the message says so.
    fn play_edit_live(&mut self) {
        let (Some(player), Some(studio), Some(playing_map)) =
            (&self.player, &self.studio, &self.playing_time_map)
        else {
            return;
        };
        if !player.playing() {
            return;
        }
        let scheduled: ScheduledSong = match scheduled_song(self.session.playing_song(), studio) {
            Ok(scheduled) => scheduled,
            Err(problem) => {
                self.session
                    .say_with_hints(MessageKind::Problem, problem.text, problem.detail);
                return;
            }
        };
        if scheduled.time_map != *playing_map {
            self.session.say(
                MessageKind::Done,
                String::from(
                    "Heard from the next Play: this edit moves bars or changes the tempo.",
                ),
            );
            return;
        }
        if let Err(problem) = player.replace_events(ChangedEvents {
            events: scheduled.events,
            note_outputs: scheduled.note_outputs,
        }) {
            self.session.say(MessageKind::Problem, problem);
        }
    }

    /// The song file's path, for the window's title.
    #[must_use]
    pub fn song_path(&self) -> &PathBuf {
        &self.song_file.path
    }
}

/// When each position of a song falls once it plays: its starting tempo,
/// its tempo changes and its length. Two songs with the same time map play
/// each tick at the same instant, so the player can swap one for the other
/// while it plays.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TimeMap {
    tempo: Tempo,
    tempo_changes: Vec<TempoChange>,
    stretch_length: ScoreLength,
}

/// A song planned against the studio and scheduled for the player.
struct ScheduledSong {
    events: Vec<ScheduledEvent>,
    clock_port: OutputPortName,
    /// Each note track's port and channel, silenced when playing stops.
    note_outputs: Vec<(OutputPortName, MidiChannel)>,
    time_map: TimeMap,
}

/// Why a song cannot be played: the message for the musician, and the
/// detail that goes only into the message list's copy (Ctrl+?).
struct CannotPlay {
    text: String,
    detail: Vec<String>,
}

impl CannotPlay {
    /// A problem with no detail beyond its message.
    fn said(text: String) -> CannotPlay {
        CannotPlay {
            text,
            detail: Vec::new(),
        }
    }
}

/// Plans `song` against `studio` and schedules every event.
///
/// # Errors
///
/// When the song cannot be planned or scheduled, said for the musician.
fn scheduled_song(song: &Song, studio: &StudioConfiguration) -> Result<ScheduledSong, CannotPlay> {
    let plan: SongPlan = plan_song(song, studio).map_err(|error: PlanError| CannotPlay {
        text: format!("Cannot play: {error}"),
        detail: error.detail(),
    })?;
    let events: Vec<ScheduledEvent> = schedule(
        &plan.clock_port,
        &plan.note_tracks,
        &plan.control_tracks,
        plan.stretch_length,
    )
    .map_err(|error| CannotPlay::said(format!("Cannot play: {error}")))?;
    Ok(ScheduledSong {
        events,
        note_outputs: plan
            .note_tracks
            .iter()
            .map(|track| (track.port().clone(), track.channel()))
            .collect(),
        time_map: TimeMap {
            tempo: plan.tempo,
            tempo_changes: plan.tempo_changes,
            stretch_length: plan.stretch_length,
        },
        clock_port: plan.clock_port,
    })
}

/// What the message line says when playing starts.
fn describe_play(
    entry: &EntryView,
    range_last: Option<&EntryView>,
    from_start: bool,
    looping: bool,
    preview: bool,
) -> String {
    let what: &str = if preview { "the preview" } else { "the song" };
    if from_start {
        format!("Playing {what} from the start. Space stops.")
    } else if looping && let Some(last) = range_last {
        format!(
            "Looping \"{}\" to \"{}\" in {what}. Space stops.",
            entry.section_name, last.section_name
        )
    } else if looping {
        format!("Looping \"{}\" in {what}. Space stops.", entry.section_name)
    } else {
        format!(
            "Playing {what} from \"{}\". Space stops.",
            entry.section_name
        )
    }
}
