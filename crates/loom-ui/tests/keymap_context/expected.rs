#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Shell,
    Field,
    PalettePlain,
    PaletteField,
    Menu,
    Outside,
}

impl Place {
    pub(super) const ALL: [Self; 6] = [
        Self::Shell,
        Self::Field,
        Self::PalettePlain,
        Self::PaletteField,
        Self::Menu,
        Self::Outside,
    ];

    pub(super) const fn focus_key(self) -> &'static str {
        match self {
            Self::Shell => "shell-focus",
            Self::Field => "shell-field",
            Self::PalettePlain => "palette-focus",
            Self::PaletteField => "palette-field",
            Self::Menu => "menu-focus",
            Self::Outside => "outside-focus",
        }
    }
}

const SHELL_PLACES: &[Place] = &[
    Place::Shell,
    Place::Field,
    Place::PalettePlain,
    Place::PaletteField,
    Place::Menu,
];
const SHELL_FIELD_MENU: &[Place] = &[Place::Shell, Place::Field, Place::Menu];
const PALETTE_PLACES: &[Place] = &[Place::PalettePlain, Place::PaletteField];
const PALETTE_FIELD_ONLY: &[Place] = &[Place::PaletteField];
const MENU_ONLY: &[Place] = &[Place::Menu];
const SHELL_ONLY: &[Place] = &[Place::Shell];
const PLAYBACK_PLACES: &[Place] = &[Place::Shell, Place::PalettePlain, Place::Menu];

struct ExpectedRow {
    key: &'static str,
    action: &'static str,
    places: &'static [Place],
}

const EXPECTED: [ExpectedRow; 42] = [
    ExpectedRow {
        key: "mod+1",
        action: "loom.show-albums",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "mod+b",
        action: "loom.toggle-sidebar",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "mod+2",
        action: "loom.show-artists",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "mod+comma",
        action: "loom.open-settings",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "mod+q",
        action: "loom.quit",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "mod+k",
        action: "loom.open-command-palette",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "f5",
        action: "loom.refresh-library",
        places: SHELL_PLACES,
    },
    ExpectedRow {
        key: "mod+r",
        action: "loom.refresh-library",
        places: SHELL_FIELD_MENU,
    },
    ExpectedRow {
        key: "escape",
        action: "loom.close-command-palette",
        places: PALETTE_PLACES,
    },
    ExpectedRow {
        key: "tab",
        action: "loom.next-palette-filter",
        places: PALETTE_PLACES,
    },
    ExpectedRow {
        key: "shift+tab",
        action: "loom.previous-palette-filter",
        places: PALETTE_PLACES,
    },
    ExpectedRow {
        key: "mod+r",
        action: "loom.palette-start-radio",
        places: PALETTE_PLACES,
    },
    ExpectedRow {
        key: "mod+shift+n",
        action: "loom.palette-play-next",
        places: PALETTE_PLACES,
    },
    ExpectedRow {
        key: "mod+shift+a",
        action: "loom.palette-add-to-queue",
        places: PALETTE_PLACES,
    },
    ExpectedRow {
        key: "down",
        action: "loom.select-next-result",
        places: PALETTE_FIELD_ONLY,
    },
    ExpectedRow {
        key: "up",
        action: "loom.select-previous-result",
        places: PALETTE_FIELD_ONLY,
    },
    ExpectedRow {
        key: "up",
        action: "loom.menu-up",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "down",
        action: "loom.menu-down",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "enter",
        action: "loom.menu-confirm",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "escape",
        action: "loom.menu-back",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "left",
        action: "loom.menu-back",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "p",
        action: "loom.menu-play",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "n",
        action: "loom.menu-play-next",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "q",
        action: "loom.menu-add-to-queue",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "a",
        action: "loom.menu-add-to-playlist",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "l",
        action: "loom.menu-favorite",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "g",
        action: "loom.menu-go-to-album",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "r",
        action: "loom.menu-go-to-artist",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "m",
        action: "loom.menu-start-mix",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "s",
        action: "loom.menu-share",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "backspace",
        action: "loom.menu-remove",
        places: MENU_ONLY,
    },
    ExpectedRow {
        key: "space",
        action: "loom.toggle-playback",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+right",
        action: "loom.next-track",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+left",
        action: "loom.previous-track",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "shift+right",
        action: "loom.seek-forward",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "shift+left",
        action: "loom.seek-backward",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+up",
        action: "loom.volume-up",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+down",
        action: "loom.volume-down",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+shift+m",
        action: "loom.toggle-mute",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+s",
        action: "loom.toggle-shuffle",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "mod+shift+r",
        action: "loom.cycle-repeat",
        places: PLAYBACK_PLACES,
    },
    ExpectedRow {
        key: "escape",
        action: "loom.close-now-playing",
        places: SHELL_ONLY,
    },
];

pub(super) fn unique_keys() -> Vec<&'static str> {
    let mut keys = Vec::new();
    for row in &EXPECTED {
        if !keys.contains(&row.key) {
            keys.push(row.key);
        }
    }
    keys
}

pub(super) fn expected_action(key: &str, place: Place) -> Option<&'static str> {
    let mut found = None;
    for row in &EXPECTED {
        if row.key == key && row.places.contains(&place) {
            assert!(found.is_none(), "two rows expect {key} at {place:?}");
            found = Some(row.action);
        }
    }
    found
}
