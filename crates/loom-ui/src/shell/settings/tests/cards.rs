use loom_domain::Settings;

use super::super::SettingsSection;
use super::{Opened, text_present};
use crate::fixtures::FakeLibrary;

const CARD_RADIUS: f32 = 12.0;
const GENERAL_SUBTITLE: &str = "Where Loom opens";
const APPEARANCE_TITLE: &str = "Theme";
const PLAYBACK_SUBTITLE: &str = "Applies to every server";
const NAVIGATION_TITLE: &str = "Navigation";
const NAVIGATION_SUBTITLE: &str = "Work while the library window is focused";
const PLAYBACK_TITLE: &str = "Playback";
const PLAYBACK_CAPTION: &str = "Work anywhere except while typing in a field";
const SCAN_TITLE: &str = "Library scan";
const FOLDERS_TITLE: &str = "Music folders";
const SHARES_TITLE: &str = "Shared links";

fn opened(section: SettingsSection) -> Opened {
    let mut opened = Opened::memory(FakeLibrary::with_music_folders(), Settings::default());
    opened.open_section(section);
    opened
}

fn sits_in_a_card(opened: &Opened, text: &str) -> Vec<bool> {
    let elements = opened.runtime.elements();
    elements
        .iter()
        .filter(|element| element.text.as_deref() == Some(text))
        .map(|element| {
            let mut parent = element.parent;
            while let Some(ancestor) = parent.and_then(|index| elements.get(index)) {
                if (ancestor.radius - CARD_RADIUS).abs() < f32::EPSILON {
                    return true;
                }
                parent = ancestor.parent;
            }
            false
        })
        .collect()
}

#[test]
fn a_card_alone_in_its_section_has_no_header() {
    for (section, header) in [
        (SettingsSection::General, GENERAL_SUBTITLE),
        (SettingsSection::Appearance, APPEARANCE_TITLE),
        (SettingsSection::Playback, PLAYBACK_SUBTITLE),
    ] {
        let opened = opened(section);
        assert!(!text_present(&opened.runtime, header), "{header}");
    }
}

#[test]
fn shortcut_titles_sit_outside_their_cards() {
    let opened = opened(SettingsSection::Shortcuts);
    for title in [NAVIGATION_TITLE, PLAYBACK_TITLE, PLAYBACK_CAPTION] {
        let found = sits_in_a_card(&opened, title);
        assert!(!found.is_empty(), "{title} is shown");
        assert!(found.iter().all(|inside| !inside), "{title} is outside");
    }
    assert!(!text_present(&opened.runtime, NAVIGATION_SUBTITLE));
}

#[test]
fn library_titles_sit_outside_their_cards() {
    let opened = opened(SettingsSection::Library);
    for title in [SCAN_TITLE, FOLDERS_TITLE, SHARES_TITLE] {
        let found = sits_in_a_card(&opened, title);
        assert!(
            found.iter().all(|inside| !inside),
            "{title} is outside its card"
        );
    }
    assert_eq!(sits_in_a_card(&opened, FOLDERS_TITLE), [false]);
}
