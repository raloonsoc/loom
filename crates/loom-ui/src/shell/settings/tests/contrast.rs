use loom_domain::{ContrastPreference, Settings, StartView, Theme, WindowMaterial};
use rune::Runtime;

use super::super::SettingsSection;
use super::{Opened, text_present};
use crate::Shell;
use crate::fixtures::FakeLibrary;
use crate::shell::LibraryView;
use crate::shell::playlist_shelf::entry_id;
use crate::shell::test_support::{border_color, settle};
use crate::window_material::WINDOW_TINT_KEY;

const SYSTEM_ID: &str = "contrast-system";
const STANDARD_ID: &str = "contrast-standard";
const INCREASED_ID: &str = "contrast-increased";
const BLURRED_ID: &str = "material-blurred";
const OPAQUE_ID: &str = "material-opaque";
const WINDOW_NOTE: &str = "Contrast is increased, so Loom stays opaque";
const APPEARANCE_NAV_ID: &str = "settings-appearance";
const GRID_LAYOUT_ID: &str = "album-layout-grid";
const LIST_LAYOUT_ID: &str = "album-layout-list";

fn open_with(contrast: ContrastPreference) -> Opened {
    Opened::memory(
        FakeLibrary::default(),
        Settings {
            contrast,
            theme: Theme::Light,
            window_material: WindowMaterial::Blurred,
            start_view: StartView::Albums,
            ..Settings::default()
        },
    )
}

fn tinted(runtime: &Runtime<Shell>) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.key.as_deref() == Some(WINDOW_TINT_KEY))
}

fn disabled(runtime: &Runtime<Shell>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.key.as_deref() == Some(key) && element.disabled)
}

fn set_system_increased(opened: &mut Opened, increased: bool) {
    opened.runtime.set_system_increased_contrast(increased);
    settle(&mut opened.runtime);
    opened.runtime.frame(0.0);
}

#[test]
fn the_chosen_contrast_is_saved_and_survives_a_restart() {
    let mut opened = open_with(ContrastPreference::System);
    opened.open_section(SettingsSection::Appearance);
    assert!(text_present(&opened.runtime, "Contrast"));

    for (id, contrast) in [
        (INCREASED_ID, ContrastPreference::Increased),
        (STANDARD_ID, ContrastPreference::Standard),
        (SYSTEM_ID, ContrastPreference::System),
        (INCREASED_ID, ContrastPreference::Increased),
    ] {
        opened.click(id);
        opened.pump();
        assert_eq!(opened.saved().contrast, contrast);
    }

    let reopened = opened.reopen(FakeLibrary::default());
    assert!(!tinted(&reopened.runtime));
}

#[test]
fn only_the_system_choice_follows_the_operating_system() {
    for (contrast, increased_with_system) in [
        (ContrastPreference::System, true),
        (ContrastPreference::Standard, false),
    ] {
        let mut opened = open_with(contrast);
        assert!(tinted(&opened.runtime), "{contrast:?} starts translucent");

        set_system_increased(&mut opened, true);
        assert_eq!(!tinted(&opened.runtime), increased_with_system);

        set_system_increased(&mut opened, false);
        assert!(tinted(&opened.runtime), "{contrast:?} goes back");
    }
}

#[test]
fn increased_contrast_makes_the_window_opaque_and_gives_the_choice_back() {
    let mut opened = open_with(ContrastPreference::Standard);
    opened.open_section(SettingsSection::Appearance);
    assert!(tinted(&opened.runtime));
    assert!(!disabled(&opened.runtime, BLURRED_ID));

    opened.click(INCREASED_ID);
    opened.pump();
    assert!(!tinted(&opened.runtime));
    assert!(text_present(&opened.runtime, WINDOW_NOTE));
    assert!(disabled(&opened.runtime, BLURRED_ID));
    assert!(disabled(&opened.runtime, OPAQUE_ID));

    opened.click(OPAQUE_ID);
    opened.pump();
    assert_eq!(opened.saved().window_material, WindowMaterial::Blurred);

    opened.click(STANDARD_ID);
    opened.pump();
    assert!(tinted(&opened.runtime));
    assert!(!text_present(&opened.runtime, WINDOW_NOTE));
    assert!(!disabled(&opened.runtime, BLURRED_ID));
}

#[test]
fn selected_entries_have_a_border_only_with_increased_contrast() {
    for (contrast, bordered) in [
        (ContrastPreference::Standard, false),
        (ContrastPreference::Increased, true),
    ] {
        let mut opened = open_with(contrast);
        let albums = LibraryView::Albums.entry_id();
        let artists = LibraryView::Artists.entry_id();
        opened.click(albums);
        opened.pump();
        assert_eq!(border_color(&opened.runtime, albums).is_some(), bordered);
        assert_eq!(border_color(&opened.runtime, artists), None);
        assert_eq!(
            border_color(&opened.runtime, GRID_LAYOUT_ID)
                != border_color(&opened.runtime, LIST_LAYOUT_ID),
            bordered
        );

        let playlist = entry_id(0);
        opened.click(&playlist);
        opened.pump();
        assert_eq!(border_color(&opened.runtime, &playlist).is_some(), bordered);
        assert_eq!(border_color(&opened.runtime, &entry_id(1)), None);

        opened.open_section(SettingsSection::Appearance);
        for selected in [APPEARANCE_NAV_ID, "theme-light"] {
            assert_eq!(
                border_color(&opened.runtime, selected).is_some(),
                bordered,
                "{selected} with {contrast:?}"
            );
        }
        assert_eq!(border_color(&opened.runtime, "theme-dark"), None);
    }
}
