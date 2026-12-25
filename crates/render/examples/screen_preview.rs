//! Draws one frame of the editor's screen on the CPU, in colour, without a
//! window or GPU, to check the layout of each view.
//!
//! `cargo run --release -p render --example screen_preview -- [WIDTH HEIGHT] [STEP ...]`
//!
//! Loads `songs_canonical/composer/composer_demo.song` and the two
//! libraries in `library/`, carries out the steps, and writes
//! `scratch/screen_preview.ppm` (default 2560 × 1440). Steps, in order:
//!
//! | Step | Does |
//! |---|---|
//! | `song=PATH` | first step only: opens that song instead |
//! | `mode=N` | picks mode N, as F1 to F5 do (1 Arrange Song Sections, 2 Compose Sections, 3 Section Editor, 4 Song Harmony, 5 Track Harmony) |
//! | `entry=N` | selects entry N (1 the first) |
//! | `bars=N` | widens the selection to N bars |
//! | `track=N` | selects voice track N (1 the first) |
//! | `library` | switches to the library browser (shows a preview) |
//! | `down=N` | moves the library cursor (or selection) down N rows |
//! | `rhythms` | the rhythm tab |
//! | `enter` | keeps the preview |
//! | `right=N` | moves the selection right N times (the next note on the staff) |
//! | `tone=N` | moves the selected notes N chord tones (negative: down) |
//! | `extend=N` | adds the next N notes to the selection (Shift+Right) |
//! | `insert` | inserts a copy of the selected note after it (I); in a full bar, the bar is held over full |
//! | `wrap` | opens the function chooser for the selected notes (`(`) |
//! | `text` | opens the selected element's text to edit (E) |
//! | `leave` | Ctrl+Right: with a bar held, asks before leaving it |
//! | `convert` | changes the selected line between coupled and sampled (twice: ask, then do) |
//! | `hide` | hides the selected line, or shows it again (H in F3) |
//! | `mute` | mutes the selected line's track, or unmutes it (M in F3) |
//! | `itself` | selects the selected line itself, not a note (Alt+Home in F3) |
//! | `barwidth=N` | the staff's bars N steps wider (negative: narrower, more across) |
//! | `playing=TICKS` | draws the playhead at TICKS from the song's start |
//! | `empty` | the screen with no song open |
//! | `menu` | opens the File menu (as F10 does) |
//! | `browser` | opens the folder browser on a made-up listing |
//! | `browser_many` | opens the folder browser on a listing of 40 folders, to see the scroll bar |
//! | `settings`, `settings_type`, `settings_clef`, `settings_notes`, `settings_layer`, `settings_rename`, `settings_new`, `settings_delete` | the song settings dialog on the third row (a track), plain, with the type choice open, the clef choice open, the notes choice open, a layer name being typed, its name being typed, a new track's name being typed, or the delete question |
//! | `settings_studio`, `settings_studio_none`, `settings_studio_typing`, `settings_studio_remove` | the same dialog with the studio pane chosen, with no studio file, with a port's name being typed, or the remove question for a port |
//! | `new_song_browser`, `new_song_name`, `new_song_problem` | choosing the folder for a new song, typing its name, and the prompt with a refusal |
//! | `repair` | the repair screen for a song and studio with three mistakes (canonical `repair/junk_lines`) |
//! | `repair_edit` | the same, typing over the first problem line |
//! | `repair_toss` | the same after tossing the first problem line |
//! | `browser_down=N` | moves the browser's selection down N rows |
//! | `browser_wheel=N` | scrolls the browser's view down N rows, as the wheel does |
//! | `confirm` | asks the quit question |
//! | `f1=KEYS` | F1 keys, comma separated: `up`, `down`, `left`, `right`, `enter`, `esc`, `plus`, `minus`, `delete`, `tab`, `new`, `entry`, `key` (the key dialog, K), `tempo` (the tempo dialog, T), `section` (the section settings form, S), `deletesection` |
//! | `type=TEXT` | types TEXT into the open F1 dialog |
//! | `png=LEFT,TOP,WIDTH,HEIGHT` | anywhere: that part of the frame is also written to `scratch/screen_preview.png` |

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use composer::arrange_editor::ArrangeKey;
use composer::folder_browser::{BrowserEntry, BrowserEntryKind};
use composer::library::{Libraries, LibraryTab};
use composer::repair::{Repair, RepairFile, RepairFileKind};
use composer::session::{Command, MeterRow, Mode, Session};
use composer::shell::{Confirmation, Pending, Shell, ShellKey};
use composer::song_document::SongDocument;
use render::canvas::Frame;
use render::glyph_atlas::GlyphAtlas;
use render::glyph_instance::GlyphInstance;
use render::line_instance::LineInstance;
use render::screen::{Content, PlayView, draw_screen};

const SONG: &str = include_str!("../../../songs_canonical/composer/composer_demo.song");
const SETTINGS_STUDIO: &str =
    include_str!("../../../songs_canonical/song_settings/studio_base.studio");
const JUNK_SONG: &str = include_str!("../../../songs_canonical/repair/junk_lines.song");
const JUNK_STUDIO: &str = include_str!("../../../songs_canonical/repair/junk_lines.studio");
const PROGRESSIONS: &str = include_str!("../../../library/Progressions.library");
const RHYTHMS: &str = include_str!("../../../library/Rhythms.library");

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn number(argument: &str, prefix: &str) -> Result<usize, String> {
    argument[prefix.len()..]
        .parse()
        .map_err(|_| format!("{argument:?}: give a whole number after {prefix}"))
}

// The steps are one list, read top to bottom.
#[allow(clippy::too_many_lines)]
fn run() -> Result<(), String> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let (width_pixels, height_pixels): (u32, u32) = if arguments.len() >= 2
        && arguments[0].parse::<u32>().is_ok()
        && arguments[1].parse::<u32>().is_ok()
    {
        let width: u32 = arguments
            .remove(0)
            .parse()
            .map_err(|_| String::from("width"))?;
        let height: u32 = arguments
            .remove(0)
            .parse()
            .map_err(|_| String::from("height"))?;
        (width, height)
    } else {
        (2560, 1440)
    };
    // `png=LEFT,TOP,WIDTH,HEIGHT`, anywhere: that part of the frame is also
    // written as a PNG.
    let png_region: Option<PngRegion> = match arguments
        .iter()
        .position(|argument: &String| argument.starts_with("png="))
    {
        Some(at) => Some(PngRegion::read(&arguments.remove(at))?),
        None => None,
    };
    let song_path: Option<String> = arguments
        .first()
        .and_then(|first| first.strip_prefix("song="))
        .map(str::to_string);
    let (song_name, song_text): (String, String) = match song_path {
        Some(path) => {
            let text: String =
                std::fs::read_to_string(&path).map_err(|e| format!("Reading {path}: {e}"))?;
            arguments.remove(0);
            (path, text)
        }
        None => (String::from("composer_demo.song"), SONG.to_string()),
    };
    let document: SongDocument =
        SongDocument::new(&song_name, song_text).map_err(|errors| errors.join("\n"))?;
    let libraries: Libraries = Libraries::read(
        "Progressions.library",
        PROGRESSIONS,
        "Rhythms.library",
        RHYTHMS,
    )
    .map_err(|errors| errors.join("\n"))?;
    let mut session: Session = Session::new(document, libraries);
    let mut play: PlayView = PlayView {
        playing: false,
        looping: false,
        position_ticks: None,
        // The preview draws one frame, as if played from the song's start.
        start_ticks: Some(0),
        status: String::from("preview: no MIDI output"),
    };
    let mut shell: Shell = Shell::new();
    shell.set_can_save(true);
    let mut song_shown: bool = true;
    let mut repair: Option<Repair> = None;
    let atlas: GlyphAtlas = GlyphAtlas::embedded().map_err(|e| e.to_string())?;
    // As the window does after each key: a frame is drawn, and where the
    // staff's tracks scroll to is written back to the session.
    let settle = |session: &mut Session, shell: &Shell, play: &PlayView| -> Result<(), String> {
        // Preview sizes are far below 2^24, so the conversion to f32 is exact.
        #[allow(clippy::cast_precision_loss)]
        let frame: Frame = draw_screen(
            &Content::Song(session),
            shell,
            None,
            play,
            &atlas,
            width_pixels as f32,
            height_pixels as f32,
        )
        .map_err(|e| e.to_string())?;
        if let Some(first) = frame.staff_first_scrolled_track {
            session.staff_first_scrolled_track = first;
        }
        Ok(())
    };
    for argument in &arguments {
        if song_shown && repair.is_none() {
            settle(&mut session, &shell, &play)?;
        }
        let command: Option<Command> = match argument.as_str() {
            "empty" => {
                song_shown = false;
                shell.set_can_save(false);
                shell.say(
                    composer::session::MessageKind::Problem,
                    String::from("Demo.song has 2 mistakes. They are listed in the repair view."),
                );
                None
            }
            "repair" | "repair_edit" | "repair_toss" => {
                let mut view: Repair = Repair::new(
                    vec![
                        RepairFile {
                            kind: RepairFileKind::Song,
                            file_name: String::from("junk_lines.song"),
                            text: JUNK_SONG.to_string(),
                        },
                        RepairFile {
                            kind: RepairFileKind::Studio,
                            file_name: String::from("junk_lines.studio"),
                            text: JUNK_STUDIO.to_string(),
                        },
                    ],
                    "24 Nov 2026",
                );
                match argument.as_str() {
                    "repair_edit" => view.begin_edit(),
                    "repair_toss" => view.toss_selected(),
                    _ => {}
                }
                repair = Some(view);
                shell.say(
                    composer::session::MessageKind::Problem,
                    String::from("3 mistakes to repair in junk_lines.song. Playing and editing are off until they are fixed."),
                );
                None
            }
            "menu" => {
                shell.handle_key(ShellKey::OpenMenu);
                None
            }
            "new_song_browser" | "new_song_name" | "new_song_problem" => {
                let parent: PathBuf = PathBuf::from("/home/jim/Documents/Live_Lead_Sheet/songs");
                shell.open_new_song_browser(parent.clone());
                if let Some(browser) = shell.browser_mut() {
                    let listing: Vec<BrowserEntry> = [
                        ("Demo", BrowserEntryKind::SongFolder),
                        ("LilyPond", BrowserEntryKind::Folder),
                    ]
                    .iter()
                    .map(|(name, kind)| BrowserEntry {
                        name: (*name).to_string(),
                        kind: *kind,
                    })
                    .collect();
                    browser.set_listing(parent, listing);
                }
                if argument != "new_song_browser" {
                    shell.handle_key(ShellKey::Down);
                    shell.handle_key(ShellKey::Clef);
                }
                if argument == "new_song_problem" {
                    shell.new_folder_say(String::from(
                        "A folder or file named Blue Bossa is already there. Type another name.",
                    ));
                }
                None
            }
            "browser" => {
                shell.open_browser(PathBuf::from("/home/jim/Documents/Live_Lead_Sheet/songs"));
                if let Some(browser) = shell.browser_mut() {
                    let listing: Vec<BrowserEntry> = [
                        ("Demo", BrowserEntryKind::SongFolder),
                        ("Meter_control", BrowserEntryKind::SongFolder),
                        ("Tempo_marks", BrowserEntryKind::SongFolder),
                        ("LilyPond", BrowserEntryKind::Folder),
                        ("jimsong1.song", BrowserEntryKind::SongFile),
                        ("Legato_test.song", BrowserEntryKind::SongFile),
                    ]
                    .iter()
                    .map(|(name, kind)| BrowserEntry {
                        name: (*name).to_string(),
                        kind: *kind,
                    })
                    .collect();
                    browser.set_listing(
                        PathBuf::from("/home/jim/Documents/Live_Lead_Sheet/songs"),
                        listing,
                    );
                }
                None
            }
            "browser_many" => {
                let folder: PathBuf = PathBuf::from("/home/jim/Documents/Live_Lead_Sheet/songs");
                shell.open_browser(folder.clone());
                if let Some(browser) = shell.browser_mut() {
                    let listing: Vec<BrowserEntry> = (1..=40)
                        .map(|number: u32| BrowserEntry {
                            name: format!("Song_folder_{number:02}"),
                            kind: if number.is_multiple_of(3) {
                                BrowserEntryKind::SongFolder
                            } else {
                                BrowserEntryKind::Folder
                            },
                        })
                        .collect();
                    browser.set_listing(folder, listing);
                }
                None
            }
            other if other.starts_with("browser_wheel=") => {
                shell.scroll(
                    isize::try_from(number(other, "browser_wheel=")?).map_err(|e| e.to_string())?,
                    None,
                );
                None
            }
            other if other.starts_with("browser_down=") => {
                for _ in 0..number(other, "browser_down=")? {
                    shell.handle_key(ShellKey::Down);
                }
                None
            }
            "settings"
            | "settings_type"
            | "settings_clef"
            | "settings_notes"
            | "settings_layer"
            | "settings_rename"
            | "settings_new"
            | "settings_delete"
            | "settings_studio"
            | "settings_studio_typing"
            | "settings_studio_remove"
            | "settings_studio_none" => {
                let names: Vec<String> = session
                    .document()
                    .song()
                    .tracks()
                    .iter()
                    .map(|track| track.name().to_string())
                    .collect();
                let options = composer::song_settings::all_type_options(&session);
                let clefs = session
                    .document()
                    .song()
                    .tracks()
                    .iter()
                    .map(|track| match track.kind() {
                        vocabulary::song::TrackKind::Voice { clef, .. } => Some(*clef),
                        vocabulary::song::TrackKind::ClockAndTransport => None,
                    })
                    .collect();
                let studio = if argument == "settings_studio_none" {
                    None
                } else {
                    Some(
                        song_text::studio_file::parse_studio("studio_base.studio", SETTINGS_STUDIO)
                            .map_err(|errors| format!("studio_base.studio: {errors:?}"))?,
                    )
                };
                shell.open_settings(composer::settings_view::SettingsSnapshot {
                    title: session.document().song().name().to_string(),
                    track_names: names,
                    track_types: session
                        .document()
                        .song()
                        .tracks()
                        .iter()
                        .map(composer::song_settings::TrackType::of)
                        .collect(),
                    track_clefs: clefs,
                    track_notes: session
                        .document()
                        .song()
                        .tracks()
                        .iter()
                        .map(|track| match track.kind() {
                            vocabulary::song::TrackKind::Voice { notes, .. } => Some(*notes),
                            vocabulary::song::TrackKind::ClockAndTransport => None,
                        })
                        .collect(),
                    type_options: options,
                    needs: composer::studio_settings::StudioNeeds::default(),
                    studio,
                });
                // The first track row, for the steps that act on a track.
                for _ in 0..3 {
                    shell.handle_key(ShellKey::Down);
                }
                match argument.as_str() {
                    "settings_type" => {
                        shell.handle_key(ShellKey::Type);
                    }
                    "settings_clef" => {
                        shell.handle_key(ShellKey::Clef);
                    }
                    "settings_notes" => {
                        shell.handle_key(ShellKey::Notes);
                    }
                    "settings_layer" => {
                        shell.handle_key(ShellKey::Layer);
                        shell.type_text("2 Inner");
                    }
                    "settings_rename" => {
                        shell.handle_key(ShellKey::Enter);
                    }
                    "settings_new" => {
                        shell.handle_key(ShellKey::New);
                        shell.type_text("Pad");
                    }
                    "settings_delete" => {
                        shell.handle_key(ShellKey::DeleteObject);
                    }
                    "settings_studio" | "settings_studio_none" => {
                        shell.handle_key(ShellKey::Tab);
                        shell.handle_key(ShellKey::Down);
                    }
                    "settings_studio_typing" | "settings_studio_remove" => {
                        shell.handle_key(ShellKey::Tab);
                        // The first port row.
                        for _ in 0..2 {
                            shell.handle_key(ShellKey::Down);
                        }
                        shell.handle_key(if argument == "settings_studio_remove" {
                            ShellKey::DeleteObject
                        } else {
                            ShellKey::Enter
                        });
                    }
                    _ => {}
                }
                None
            }
            "confirm" => {
                shell.ask(Confirmation {
                    question: String::from("Unsaved edits in Demo.song. Quit without saving?"),
                    yes_label: String::from("Quit"),
                    no_label: String::from("Stay"),
                    pending: Pending::Quit,
                });
                None
            }
            other if other.starts_with("mode=") => {
                let key: usize = number(other, "mode=")?;
                let mode: Mode = *Mode::ALL
                    .get(key.saturating_sub(1))
                    .ok_or_else(|| format!("{other:?}: modes are 1 to 5"))?;
                Some(Command::SetMode(mode))
            }
            "library" => Some(Command::SwitchPane),
            "rhythms" => Some(Command::SetTab(LibraryTab::Rhythms)),
            "enter" => Some(Command::Commit),
            other if other.starts_with("entry=") => Some(Command::SelectEntry(
                number(other, "entry=")?.saturating_sub(1),
            )),
            other if other.starts_with("track=") => Some(Command::SelectTrack(
                number(other, "track=")?.saturating_sub(1),
            )),
            other if other.starts_with("bars=") => {
                for _ in 1..number(other, "bars=")? {
                    session.handle(Command::ExtendRight);
                }
                None
            }
            other if other.starts_with("down=") => {
                for _ in 0..number(other, "down=")? {
                    session.handle(Command::Down);
                    settle(&mut session, &shell, &play)?;
                }
                None
            }
            other if other.starts_with("up=") => {
                for _ in 0..number(other, "up=")? {
                    session.handle(Command::Up);
                    settle(&mut session, &shell, &play)?;
                }
                None
            }
            // Ins: in F3 the line menu.
            "ins" => Some(Command::OpenLineMenu),
            other if other.starts_with("right=") => {
                for _ in 0..number(other, "right=")? {
                    session.handle(Command::Right);
                }
                None
            }
            "convert" => Some(Command::ConvertLineForm),
            // H in F3: the selected line hidden or shown again.
            "hide" => Some(Command::ToggleLineHidden),
            "mute" => Some(Command::ToggleLineMute),
            // Alt+Home in F3: the selected line itself selected.
            "itself" => Some(Command::SelectLineItself),
            other if other.starts_with("extend=") => {
                for _ in 0..number(other, "extend=")? {
                    session.handle(Command::ExtendRight);
                }
                None
            }
            "meter" => Some(Command::OpenMeter),
            "addmeter" => Some(Command::MeterClick(MeterRow::AddMeter)),
            other if other.starts_with("bar=") => {
                for _ in 1..number(other, "bar=")? {
                    session.handle(Command::StepBar(1));
                }
                None
            }
            "insert" => Some(Command::InsertNote { before: false }),
            "wrap" => Some(Command::WrapFunction),
            "text" => Some(Command::EditAsText),
            "rest" => Some(Command::ToggleRest),
            "leave" => Some(Command::StepSection(1)),
            other if other.starts_with("f1=") => {
                for name in other["f1=".len()..].split(',') {
                    let key: ArrangeKey = match name {
                        "up" => ArrangeKey::Up,
                        "down" => ArrangeKey::Down,
                        "left" => ArrangeKey::Left,
                        "right" => ArrangeKey::Right,
                        "enter" => ArrangeKey::Enter,
                        "esc" => ArrangeKey::Escape,
                        "plus" => ArrangeKey::Plus,
                        "minus" => ArrangeKey::Minus,
                        "delete" => ArrangeKey::Delete,
                        "tab" => ArrangeKey::NextField,
                        "new" => ArrangeKey::NewSection,
                        "entry" => ArrangeKey::AddEntry,
                        "key" => ArrangeKey::KeyDialog,
                        "tempo" => ArrangeKey::TempoDialog,
                        "section" => ArrangeKey::SectionSettings,
                        "deletesection" => ArrangeKey::DeleteSection,
                        _ => return Err(format!("{name:?} is not an F1 key in {other:?}")),
                    };
                    session.handle(Command::Arrange(key));
                }
                None
            }
            other if other.starts_with("type=") => {
                session.type_text(&other["type=".len()..]);
                None
            }
            other if other.starts_with("barwidth=") => {
                let steps: i8 = other["barwidth=".len()..]
                    .parse()
                    .map_err(|e| format!("{other:?}: {e}"))?;
                Some(Command::StaffBarWidth(steps))
            }
            other if other.starts_with("tone=") => {
                let steps: i16 = other["tone=".len()..]
                    .parse()
                    .map_err(|e| format!("{other:?}: {e}"))?;
                Some(Command::ChordTone(steps))
            }
            other if other.starts_with("playing=") => {
                play.playing = true;
                play.position_ticks =
                    Some(u64::try_from(number(other, "playing=")?).map_err(|e| e.to_string())?);
                None
            }
            other => {
                return Err(format!(
                    "{other:?} is not a step; see the doc comment at the top of the file"
                ));
            }
        };
        if let Some(command) = command {
            session.handle(command);
        }
    }
    // Preview sizes are far below 2^24, so the conversion to f32 is exact.
    #[allow(clippy::cast_precision_loss)]
    let frame: Frame = draw_screen(
        &match (&repair, song_shown) {
            (Some(view), _) => Content::Repair(view),
            (None, true) => Content::Song(&session),
            (None, false) => Content::Empty,
        },
        &shell,
        None,
        &play,
        &atlas,
        width_pixels as f32,
        height_pixels as f32,
    )
    .map_err(|e| e.to_string())?;
    let mut image: Image = Image::new(width_pixels, height_pixels)?;
    // The GPU's order: a layer's lines, then its glyphs; the overlay last.
    for (lines, glyphs) in [
        (&frame.lines, &frame.glyphs),
        (&frame.overlay_lines, &frame.overlay_glyphs),
        (&frame.top_lines, &frame.top_glyphs),
    ] {
        for line in lines {
            image.draw_line(line);
        }
        for glyph in glyphs {
            image.draw_glyph(glyph, &atlas);
        }
    }
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scratch/screen_preview.ppm");
    image.write_ppm(&path)?;
    println!(
        "{} lines, {} glyphs, {} click regions: wrote {}",
        frame.lines.len(),
        frame.glyphs.len(),
        frame.hits.len(),
        path.display()
    );
    if let Some(region) = png_region {
        let png_path: PathBuf =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scratch/screen_preview.png");
        image.write_png(&png_path, region)?;
        println!("wrote {}", png_path.display());
    }
    if let Some(message) = session.message() {
        println!("Message: {}", message.text);
    }
    Ok(())
}

/// Linear-light colour per pixel, row by row from the top, starting at the
/// theme's background.
struct Image {
    width_pixels: u32,
    height_pixels: u32,
    pixels: Vec<[f32; 3]>,
}

impl Image {
    fn new(width_pixels: u32, height_pixels: u32) -> Result<Image, String> {
        let count: usize = usize::try_from(u64::from(width_pixels) * u64::from(height_pixels))
            .map_err(|e| e.to_string())?;
        let background: [f32; 3] = [0.0091, 0.0103, 0.0130];
        Ok(Image {
            width_pixels,
            height_pixels,
            pixels: vec![background; count],
        })
    }

    fn blend(&mut self, column: i64, row: i64, color: [f32; 4], amount: f32) {
        let (Ok(column), Ok(row)): (Result<u32, _>, Result<u32, _>) =
            (u32::try_from(column), u32::try_from(row))
        else {
            return;
        };
        if column >= self.width_pixels || row >= self.height_pixels {
            return;
        }
        let Ok(index): Result<usize, _> =
            usize::try_from(u64::from(row) * u64::from(self.width_pixels) + u64::from(column))
        else {
            return;
        };
        let alpha: f32 = amount * color[3];
        let old: [f32; 3] = self.pixels[index];
        self.pixels[index] = [
            old[0] + (color[0] - old[0]) * alpha,
            old[1] + (color[1] - old[1]) * alpha,
            old[2] + (color[2] - old[2]) * alpha,
        ];
    }

    /// As the line shader: coverage by distance across the line, ends cut
    /// square.
    fn draw_line(&mut self, line: &LineInstance) {
        let half: f32 = line.thickness_pixels / 2.0;
        let (start_x, start_y): (f32, f32) = (line.start_x_pixels, line.start_y_pixels);
        let (along_x, along_y): (f32, f32) =
            (line.end_x_pixels - start_x, line.end_y_pixels - start_y);
        let length: f32 = along_x.hypot(along_y);
        if length <= 0.0 {
            return;
        }
        let (direction_x, direction_y): (f32, f32) = (along_x / length, along_y / length);
        let margin: f32 = half + 1.0;
        for row in pixel_range(
            start_y.min(line.end_y_pixels) - margin,
            start_y.max(line.end_y_pixels) + margin,
        ) {
            for column in pixel_range(
                start_x.min(line.end_x_pixels) - margin,
                start_x.max(line.end_x_pixels) + margin,
            ) {
                #[allow(clippy::cast_precision_loss)]
                let (x, y): (f32, f32) =
                    (column as f32 + 0.5 - start_x, row as f32 + 0.5 - start_y);
                let along: f32 = x * direction_x + y * direction_y;
                if !(0.0..=length).contains(&along) {
                    continue;
                }
                let across: f32 = (x * direction_y - y * direction_x).abs();
                let coverage: f32 = (half - across + 0.5).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    self.blend(column, row, line.color_linear_rgba, coverage);
                }
            }
        }
    }

    /// As the glyph shader: the field's distance, in screen pixels, gives
    /// the coverage.
    fn draw_glyph(&mut self, glyph: &GlyphInstance, atlas: &GlyphAtlas) {
        let x0: f32 = glyph.left_x_pixels;
        let y0: f32 = glyph.top_y_pixels;
        for row in pixel_range(y0, y0 + glyph.height_pixels) {
            for column in pixel_range(x0, x0 + glyph.width_pixels) {
                #[allow(clippy::cast_precision_loss)]
                let (across, down): (f32, f32) = (
                    ((column as f32 + 0.5) - x0) / glyph.width_pixels,
                    ((row as f32 + 0.5) - y0) / glyph.height_pixels,
                );
                let u: f32 = glyph.atlas_left + (glyph.atlas_right - glyph.atlas_left) * across;
                let v: f32 = glyph.atlas_top + (glyph.atlas_bottom - glyph.atlas_top) * down;
                let value: f32 = sample(atlas, u, v);
                let distance_pixels: f32 = (value - 0.5) * glyph.distance_scale_pixels;
                let coverage: f32 = (distance_pixels + 0.5).clamp(0.0, 1.0);
                self.blend(column, row, glyph.color_linear_rgba, coverage);
            }
        }
    }

    fn write_ppm(&self, path: &Path) -> Result<(), String> {
        let mut bytes: Vec<u8> =
            format!("P6\n{} {}\n255\n", self.width_pixels, self.height_pixels).into_bytes();
        for pixel in &self.pixels {
            for channel in pixel {
                bytes.push(srgb_byte(*channel));
            }
        }
        std::fs::write(path, bytes).map_err(|e| format!("Writing {}: {e}", path.display()))
    }

    /// The pixels of `region` as a PNG: 8-bit RGB, the image data in
    /// stored (uncompressed) deflate blocks, which every PNG reader takes.
    fn write_png(&self, path: &Path, region: PngRegion) -> Result<(), String> {
        let right: u32 = region
            .left
            .saturating_add(region.width)
            .min(self.width_pixels);
        let bottom: u32 = region
            .top
            .saturating_add(region.height)
            .min(self.height_pixels);
        if right <= region.left || bottom <= region.top {
            return Err(format!(
                "png={},{},{},{}: the region lies outside the {} × {} frame",
                region.left,
                region.top,
                region.width,
                region.height,
                self.width_pixels,
                self.height_pixels
            ));
        }
        // Each row: filter type 0 (none), then its pixels.
        let mut raw: Vec<u8> = Vec::new();
        for row in region.top..bottom {
            raw.push(0);
            for column in region.left..right {
                let index: usize = usize::try_from(
                    u64::from(row) * u64::from(self.width_pixels) + u64::from(column),
                )
                .map_err(|e| e.to_string())?;
                for channel in self.pixels[index] {
                    raw.push(srgb_byte(channel));
                }
            }
        }
        let mut header: Vec<u8> = Vec::new();
        header.extend_from_slice(&(right - region.left).to_be_bytes());
        header.extend_from_slice(&(bottom - region.top).to_be_bytes());
        // 8 bits a channel, colour type 2 (RGB), deflate, no filter set, no
        // interlace.
        header.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut bytes: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        push_chunk(&mut bytes, *b"IHDR", &header);
        push_chunk(&mut bytes, *b"IDAT", &zlib_stored(&raw));
        push_chunk(&mut bytes, *b"IEND", &[]);
        std::fs::write(path, bytes).map_err(|e| format!("Writing {}: {e}", path.display()))
    }
}

/// The part of the frame `png=LEFT,TOP,WIDTH,HEIGHT` asks for, in pixels.
#[derive(Debug, Clone, Copy)]
struct PngRegion {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

impl PngRegion {
    fn read(argument: &str) -> Result<PngRegion, String> {
        let numbers: Vec<u32> = argument["png=".len()..]
            .split(',')
            .map(|text: &str| text.trim().parse::<u32>())
            .collect::<Result<Vec<u32>, _>>()
            .map_err(|_| format!("{argument:?}: write png=LEFT,TOP,WIDTH,HEIGHT in pixels"))?;
        match numbers.as_slice() {
            [left, top, width, height] => Ok(PngRegion {
                left: *left,
                top: *top,
                width: *width,
                height: *height,
            }),
            _ => Err(format!(
                "{argument:?}: write png=LEFT,TOP,WIDTH,HEIGHT in pixels"
            )),
        }
    }
}

/// A linear-light channel as an sRGB byte.
fn srgb_byte(channel: f32) -> u8 {
    // 0 ≤ sRGB × 255 ≤ 255.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte: u8 = (to_srgb(channel).clamp(0.0, 1.0) * 255.0).round() as u8;
    byte
}

/// One PNG chunk: its length, type, data and the CRC-32 of type and data.
fn push_chunk(bytes: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    // A chunk of a preview region is far below 4 GiB.
    #[allow(clippy::cast_possible_truncation)]
    let length: u32 = data.len() as u32;
    bytes.extend_from_slice(&length.to_be_bytes());
    let mut checked: Vec<u8> = kind.to_vec();
    checked.extend_from_slice(data);
    bytes.extend_from_slice(&checked);
    bytes.extend_from_slice(&crc32(&checked).to_be_bytes());
}

/// `data` in a zlib stream of stored deflate blocks (RFC 1950 and 1951),
/// each at most 65535 bytes.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    // Deflate, 32 KiB window, no dictionary; 0x7801 is a multiple of 31.
    let mut stream: Vec<u8> = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = data.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        let last: u8 = u8::from(index + 1 == blocks.len());
        stream.push(last);
        // A block is at most 65535 bytes, so its length fits in 16 bits.
        #[allow(clippy::cast_possible_truncation)]
        let length: u16 = block.len() as u16;
        stream.extend_from_slice(&length.to_le_bytes());
        stream.extend_from_slice(&(!length).to_le_bytes());
        stream.extend_from_slice(block);
    }
    if blocks.is_empty() {
        stream.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    stream.extend_from_slice(&adler32(data).to_be_bytes());
    stream
}

/// The CRC-32 PNG chunks carry (ISO 3309), bit by bit.
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The Adler-32 checksum that ends a zlib stream.
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b): (u32, u32) = (1, 0);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn pixel_range(from: f32, to: f32) -> std::ops::Range<i64> {
    // Window coordinates are far inside i64's range.
    #[allow(clippy::cast_possible_truncation)]
    let range: std::ops::Range<i64> = ((from - 0.5).ceil() as i64)..((to - 0.5).ceil() as i64);
    range
}

fn sample(atlas: &GlyphAtlas, u: f32, v: f32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let (width, height): (f32, f32) = (atlas.width_pixels as f32, atlas.height_pixels as f32);
    let x: f32 = (u * width - 0.5).clamp(0.0, width - 1.0);
    let y: f32 = (v * height - 0.5).clamp(0.0, height - 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (left, top): (usize, usize) = (x.floor() as usize, y.floor() as usize);
    let width_whole: usize = atlas.width_pixels as usize;
    let height_whole: usize = atlas.height_pixels as usize;
    let right: usize = (left + 1).min(width_whole - 1);
    let bottom: usize = (top + 1).min(height_whole - 1);
    #[allow(clippy::cast_precision_loss)]
    let (across, down): (f32, f32) = (x - left as f32, y - top as f32);
    let at = |column: usize, row: usize| -> f32 {
        f32::from(atlas.image[row * width_whole + column]) / 255.0
    };
    let upper: f32 = at(left, top) * (1.0 - across) + at(right, top) * across;
    let lower: f32 = at(left, bottom) * (1.0 - across) + at(right, bottom) * across;
    upper * (1.0 - down) + lower * down
}

fn to_srgb(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}
