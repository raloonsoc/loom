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

    const GPUI_SOURCE: &str = include_str!("../../loom-ui/src/assets.rs");
    const RASTER_PX: u32 = 48;
    const PERCENT: u32 = 100;
    const EDGE_TOLERANCE_PERCENT: u32 = 6;

    fn gpui_icons(source: &str) -> Option<Vec<(&str, &str)>> {
        let (_, block) = source.split_once("icons! {")?;
        let (block, _) = block.split_once('}')?;
        block
            .trim()
            .lines()
            .map(|line| {
                let (variant, file) = line.trim().split_once(" => \"")?;
                Some((variant, file.trim_end_matches(',').strip_suffix('"')?))
            })
            .collect()
    }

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
    fn every_name_draws_the_same_file_as_in_gpui() {
        let names: Vec<String> = IconName::ALL
            .iter()
            .map(|name| format!("{name:?}"))
            .collect();
        let ours: Vec<(&str, &str)> = names
            .iter()
            .map(String::as_str)
            .zip(IconName::ALL.iter().map(|name| name.file()))
            .collect();

        assert_eq!(Some(ours), gpui_icons(GPUI_SOURCE));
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
