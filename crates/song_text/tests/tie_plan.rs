//! Ties as the player plans them (Song Notation, section 3): a tie joins
//! only the same note or chord, and a tie into another one is refused with
//! a message that names the bar and both chords.

// A test may unwrap: a failure here is the test failing.
#![allow(clippy::unwrap_used)]

use player::song_plan::{PlanError, plan_song};
use player::studio_configuration::StudioConfiguration;
use song_text::song_file::parse_song;
use song_text::studio_file::parse_studio;
use vocabulary::song::Song;
use vocabulary::ticks::TICKS_PER_QUARTER_NOTE;

const TIE_INTO_OTHER_CHORD_SONG: &str =
    include_str!("../../../songs_canonical/tie_plan/tie_into_other_chord.song");
const TIE_PLAN_STUDIO: &str = include_str!("../../../songs_canonical/tie_plan/tie_plan.studio");

#[test]
fn a_tie_into_another_chord_is_refused_by_bar() {
    let song: Song = parse_song("tie_into_other_chord.song", TIE_INTO_OTHER_CHORD_SONG).unwrap();
    let studio: StudioConfiguration = parse_studio("tie_plan.studio", TIE_PLAN_STUDIO).unwrap();
    let refused: PlanError = plan_song(&song, &studio).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "track \"Keys\", section \"S1\", bar 2: V7 is tied to vi7. A tie joins only the same \
         note or chord. For no new gate between them, use _ (legato), not ~"
    );
    // vi7 starts at bar 3: 2 bars × 4 q/bar × ticks/q = ticks.
    let vi7_start_ticks: u64 = 2 * 4 * TICKS_PER_QUARTER_NOTE;
    assert_eq!(
        refused.detail(),
        vec![format!(
            "The note after the tie starts {vi7_start_ticks} ticks into the line."
        )]
    );
}
