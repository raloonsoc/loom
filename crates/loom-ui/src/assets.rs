use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

macro_rules! icons {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum IconName {
            $($variant),+
        }

        impl IconName {
            pub(crate) const ALL: &[Self] = &[$(Self::$variant),+];

            #[must_use]
            pub(crate) const fn path(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("loom-icons/", $file)),+
                }
            }

            #[must_use]
            pub(crate) const fn bytes(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => {
                        include_bytes!(concat!("../../../assets/icons/hugeicons/", $file))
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

pub(crate) const LOGO_PATH: &str = "loom-brand/loom-logo.svg";
const LOGO_BYTES: &[u8] = include_bytes!("../../../assets/brand/loom-logo.svg");

#[derive(Debug, Default, Clone, Copy)]
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO_PATH {
            return Ok(Some(Cow::Borrowed(LOGO_BYTES)));
        }
        match IconName::ALL.iter().find(|name| name.path() == path) {
            Some(name) => Ok(Some(Cow::Borrowed(name.bytes()))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut entries: Vec<SharedString> = IconName::ALL
            .iter()
            .map(|name| name.path())
            .chain([LOGO_PATH])
            .filter(|asset| asset.starts_with(path))
            .map(SharedString::from)
            .collect();
        entries.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::io::{Error, ErrorKind};

    use super::*;

    #[test]
    fn every_icon_loads_through_the_asset_source() -> Result<()> {
        let mut paths = HashSet::new();

        for name in IconName::ALL {
            assert!(paths.insert(name.path()), "{name:?} has a duplicate path");

            let loaded = AppAssets
                .load(name.path())?
                .ok_or_else(|| Error::new(ErrorKind::NotFound, format!("{name:?} did not load")))?;
            assert!(!loaded.is_empty(), "{name:?} is empty");

            let contents = std::str::from_utf8(&loaded)?;
            assert!(
                contents.trim_start().starts_with("<svg"),
                "{name:?} is not an SVG"
            );
            assert!(
                contents.contains("currentColor"),
                "{name:?} does not use currentColor"
            );
        }

        Ok(())
    }

    #[test]
    fn the_album_icon_is_a_music_disc_rather_than_a_photo_album() -> Result<()> {
        let loaded = AppAssets
            .load(IconName::Album.path())?
            .ok_or_else(|| Error::new(ErrorKind::NotFound, "the album icon did not load"))?;
        let contents = std::str::from_utf8(&loaded)?;

        assert!(
            contents.contains(r#"<circle cx="12" cy="12" r="10""#),
            "the album icon is not a music disc"
        );
        assert!(
            contents.contains(r#"<circle cx="12" cy="12" r="2""#),
            "the album icon is not a music disc with a centre hole"
        );

        Ok(())
    }

    #[test]
    fn the_logo_loads_as_a_themeable_svg() -> Result<()> {
        let loaded = AppAssets
            .load(LOGO_PATH)?
            .ok_or_else(|| Error::new(ErrorKind::NotFound, "the logo did not load"))?;
        let contents = std::str::from_utf8(&loaded)?;

        assert!(contents.contains("<svg"), "the logo is not an SVG");
        assert!(
            contents.contains("currentColor"),
            "the logo does not use currentColor"
        );

        Ok(())
    }
}
