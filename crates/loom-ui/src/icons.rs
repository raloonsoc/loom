use rune::Icon;

macro_rules! icons {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum IconName {
            $($variant),+
        }

        impl IconName {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            #[must_use]
            pub const fn file(self) -> &'static str {
                match self {
                    $(Self::$variant => $file),+
                }
            }

            #[must_use]
            pub fn icon(self) -> &'static Icon {
                match self {
                    $(Self::$variant => {
                        static ICON: Icon = Icon::svg(
                            $file,
                            include_str!(concat!("../../../assets/icons/hugeicons/", $file)),
                        );
                        &ICON
                    })+
                }
            }
        }
    };
}

icons! {
    Play => "play.svg",
    Pause => "pause.svg",
    Next => "next.svg",
    Previous => "previous.svg",
    Shuffle => "shuffle.svg",
    Repeat => "repeat.svg",
    Volume => "volume-high.svg",
    Search => "search-01.svg",
    Home => "home-01.svg",
    Album => "disc-3.svg",
    Artist => "user-02.svg",
    Playlist => "playlist-01.svg",
    Queue => "queue-01.svg",
    Settings => "settings-02.svg",
    Server => "server.svg",
    MusicNote => "music-note-01.svg",
    Keyboard => "keyboard.svg",
    PaintBoard => "paint-board.svg",
    Expand => "arrow-up-01.svg",
    Collapse => "arrow-down-01.svg",
    Clock => "clock-01.svg",
    Heart => "favourite.svg",
    HeartFilled => "favourite-filled.svg",
    Star => "star.svg",
    StarFilled => "star-filled.svg",
    Add => "add-01.svg",
    Delete => "delete-02.svg",
    Refresh => "refresh.svg",
    More => "more-horizontal.svg",
    AddToQueue => "play-list-add.svg",
    ChevronRight => "arrow-right-01.svg",
    ChevronLeft => "arrow-left-01.svg",
    Sort => "arrow-up-down.svg",
    Check => "tick-02.svg",
    GridView => "grid-view.svg",
    ListView => "list-view.svg",
    Sidebar => "sidebar-left.svg",
    Speaker => "speaker.svg",
    Laptop => "laptop.svg",
    Headphones => "headphones.svg",
    Monitor => "monitor.svg",
    Folder => "folder-01.svg",
    Radio => "radio-01.svg",
    Podcast => "mic-01.svg",
    Share => "share-08.svg",
}

pub static LOGO: Icon = Icon::svg(
    "loom-logo.svg",
    include_str!("../../../assets/brand/loom-logo.svg"),
);

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rune::image::{ImageError, svg_rgba};
    use rune::text::icon_coverage;

    use super::*;

    const RASTER_PX: u32 = 48;
    const PERCENT: u32 = 100;
    const EDGE_TOLERANCE_PERCENT: u32 = 6;

    fn assert_draws_the_whole_svg(name: &str, icon: &Icon) -> Result<(), ImageError> {
        let coverage = icon_coverage(icon, RASTER_PX);
        let (width, height, rgba) = svg_rgba(icon.body.as_bytes(), RASTER_PX)?;
        assert_eq!((width, height), (RASTER_PX, RASTER_PX), "{name}");
        let reference: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        assert_eq!(coverage.len(), reference.len(), "{name}");
        assert!(coverage.iter().any(|&alpha| alpha > 0), "{name} is blank");

        let ink: u32 = reference.iter().map(|&alpha| u32::from(alpha)).sum();
        let difference: u32 = coverage
            .iter()
            .zip(&reference)
            .map(|(drawn, expected)| u32::from(drawn.abs_diff(*expected)))
            .sum();
        assert!(
            difference * PERCENT <= ink * EDGE_TOLERANCE_PERCENT,
            "{name} is drawn differently from its file: {difference} of {ink}"
        );
        Ok(())
    }

    #[test]
    fn every_icon_loads() {
        let mut files = HashSet::new();

        for name in IconName::ALL {
            assert!(files.insert(name.file()), "{name:?} has a duplicate file");
            let icon = name.icon();
            let body = icon.body;
            assert!(
                body.trim_start().starts_with("<svg"),
                "{name:?} is not an SVG"
            );
            assert!(
                body.contains("currentColor"),
                "{name:?} does not use currentColor"
            );
            assert!(icon.view_box().is_some(), "{name:?} has no view box");
        }
    }

    #[test]
    fn every_icon_keeps_its_exact_file() {
        let expected = [
            (IconName::Play, "play.svg"),
            (IconName::Pause, "pause.svg"),
            (IconName::Next, "next.svg"),
            (IconName::Previous, "previous.svg"),
            (IconName::Shuffle, "shuffle.svg"),
            (IconName::Repeat, "repeat.svg"),
            (IconName::Volume, "volume-high.svg"),
            (IconName::Search, "search-01.svg"),
            (IconName::Home, "home-01.svg"),
            (IconName::Album, "disc-3.svg"),
            (IconName::Artist, "user-02.svg"),
            (IconName::Playlist, "playlist-01.svg"),
            (IconName::Queue, "queue-01.svg"),
            (IconName::Settings, "settings-02.svg"),
            (IconName::Server, "server.svg"),
            (IconName::MusicNote, "music-note-01.svg"),
            (IconName::Keyboard, "keyboard.svg"),
            (IconName::PaintBoard, "paint-board.svg"),
            (IconName::Expand, "arrow-up-01.svg"),
            (IconName::Collapse, "arrow-down-01.svg"),
            (IconName::Clock, "clock-01.svg"),
            (IconName::Heart, "favourite.svg"),
            (IconName::HeartFilled, "favourite-filled.svg"),
            (IconName::Star, "star.svg"),
            (IconName::StarFilled, "star-filled.svg"),
            (IconName::Add, "add-01.svg"),
            (IconName::Delete, "delete-02.svg"),
            (IconName::Refresh, "refresh.svg"),
            (IconName::More, "more-horizontal.svg"),
            (IconName::AddToQueue, "play-list-add.svg"),
            (IconName::ChevronRight, "arrow-right-01.svg"),
            (IconName::ChevronLeft, "arrow-left-01.svg"),
            (IconName::Sort, "arrow-up-down.svg"),
            (IconName::Check, "tick-02.svg"),
            (IconName::GridView, "grid-view.svg"),
            (IconName::ListView, "list-view.svg"),
            (IconName::Sidebar, "sidebar-left.svg"),
            (IconName::Speaker, "speaker.svg"),
            (IconName::Laptop, "laptop.svg"),
            (IconName::Headphones, "headphones.svg"),
            (IconName::Monitor, "monitor.svg"),
            (IconName::Folder, "folder-01.svg"),
            (IconName::Radio, "radio-01.svg"),
            (IconName::Podcast, "mic-01.svg"),
            (IconName::Share, "share-08.svg"),
        ];
        let actual: Vec<_> = IconName::ALL
            .iter()
            .map(|&name| (name, name.file()))
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn every_icon_is_drawn_as_its_file() -> Result<(), ImageError> {
        for name in IconName::ALL {
            assert_draws_the_whole_svg(name.file(), name.icon())?;
        }
        assert_draws_the_whole_svg("logo", &LOGO)
    }

    #[test]
    fn the_album_icon_is_a_music_disc_rather_than_a_photo_album() {
        let body = IconName::Album.icon().body;

        assert!(
            body.contains(r#"<circle cx="12" cy="12" r="10""#),
            "the album icon is not a music disc"
        );
        assert!(
            body.contains(r#"<circle cx="12" cy="12" r="2""#),
            "the album icon is not a music disc with a centre hole"
        );
    }

    #[test]
    fn the_logo_loads_as_a_themeable_svg() {
        let body = LOGO.body;

        assert!(body.contains("<svg"), "the logo is not an SVG");
        assert!(
            body.contains("currentColor"),
            "the logo does not use currentColor"
        );
        assert!(LOGO.view_box().is_some(), "the logo has no view box");
    }
}
