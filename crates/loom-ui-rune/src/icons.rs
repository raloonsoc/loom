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
    use std::path::Path;

    use super::*;

    const GPUI_SOURCE: &str = include_str!("../../loom-ui/src/assets.rs");
    const RASTER_PX: u32 = 48;
    const TRANSPARENT_ALPHA: u8 = 0;

    fn gpui_icon_files(source: &str) -> Vec<String> {
        source
            .lines()
            .filter_map(|line| {
                let (_, file) = line.split_once("=> \"")?;
                let file = file.strip_suffix("\",")?;
                Path::new(file)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
                    .then(|| file.to_owned())
            })
            .collect()
    }

    fn assert_rasterises(name: &str, body: &str) -> Result<(), Box<dyn std::error::Error>> {
        let (width, height, rgba) = rune::image::svg_rgba(body.as_bytes(), RASTER_PX)?;
        assert!(
            width > 0 && height > 0,
            "{name} rasterised to an empty image"
        );
        let expected_len = usize::try_from(width)?
            .checked_mul(usize::try_from(height)?)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or("pixel count overflowed")?;
        assert_eq!(rgba.len(), expected_len, "{name} has the wrong pixel count");
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > TRANSPARENT_ALPHA),
            "{name} rasterised fully transparent"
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
    fn the_catalog_matches_the_gpui_enum_files() {
        let mut expected = gpui_icon_files(GPUI_SOURCE);
        expected.sort_unstable();
        let mut actual: Vec<&str> = IconName::ALL.iter().map(|name| name.file()).collect();
        actual.sort_unstable();

        assert_eq!(
            actual.len(),
            expected.len(),
            "the icon count differs from GPUI"
        );
        assert!(files_are_unique(&actual), "the icon files repeat");
        assert!(
            actual
                .iter()
                .copied()
                .eq(expected.iter().map(String::as_str)),
            "the icon files differ from the GPUI catalog"
        );
    }

    fn files_are_unique(files: &[&str]) -> bool {
        let unique: HashSet<&str> = files.iter().copied().collect();
        unique.len() == files.len()
    }

    #[test]
    fn every_icon_rasterises_to_visible_pixels() -> Result<(), Box<dyn std::error::Error>> {
        for name in IconName::ALL {
            assert_rasterises(&format!("{name:?}"), name.icon().body)?;
        }
        Ok(())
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
    fn the_logo_loads_as_a_themeable_svg() -> Result<(), Box<dyn std::error::Error>> {
        let body = LOGO.body;

        assert!(body.contains("<svg"), "the logo is not an SVG");
        assert!(
            body.contains("currentColor"),
            "the logo does not use currentColor"
        );
        assert!(LOGO.view_box().is_some(), "the logo has no view box");
        assert_rasterises("logo", body)
    }
}
