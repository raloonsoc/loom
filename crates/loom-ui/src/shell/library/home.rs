mod catalog;
mod featured;
mod featured_card;
mod greeting;
mod load;
mod local_mixes;
mod made_for_you;
mod on_this_day;
mod recent;
mod render;
mod row_arrows;
mod shelves;

#[cfg(test)]
mod tests;

pub(in crate::shell::library) use render::home_page;

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use jiff::civil::Date;
use loom_domain::{Album, CoverArtId, Dated, HomeShelf, Rating, ServerId};
use loom_subsonic::SubsonicError;

use self::featured::{FeaturedDay, featured_album, forgotten_favorites};
use self::featured_card::FeaturedCard;
use self::greeting::Today;
use self::local_mixes::LocalMixes;
use self::made_for_you::{Card, Mix, MixSource, mix_sources};
use self::on_this_day::{Anniversary, anniversaries};
use self::row_arrows::RowMetrics;
use self::shelves::{DiscoveryShelf, HomeRow};
use super::PageId;
use crate::background::{Background, Task};
use crate::shell::Shell;

const EMPTY_LIBRARY: &str =
    "Your library has no albums yet. Add music to your server to see it here.";
const LOAD_FAILED: &str = "Couldn't load your music from the server.";
const FEATURED_SOURCES: [HomeShelf; 3] = [
    HomeShelf::Starred,
    HomeShelf::HighestRated,
    HomeShelf::Random,
];

pub struct Home {
    server: ServerId,
    today: Today,
    shelves: HashMap<HomeShelf, Vec<Album>>,
    settled: HashSet<HomeShelf>,
    failed: HashSet<HomeShelf>,
    featured: Option<Album>,
    featured_on: Option<Date>,
    random_on: Option<Date>,
    card: FeaturedCard,
    rediscover: Vec<Album>,
    on_this_day: Vec<Anniversary>,
    mix_sources: Vec<MixSource>,
    mixes: Vec<Mix>,
    fallback_sources: Vec<MixSource>,
    local: LocalMixes,
    row_metrics: [RowMetrics; HomeRow::COUNT],
    cover_revisions: HashMap<&'static str, u64>,
    loading: Vec<Task>,
    playing: Option<Task>,
    mix_loading: Vec<Task>,
    mixes_left: usize,
    gave_up: bool,
}

impl Home {
    pub(super) fn new(
        server: ServerId,
        now: SystemTime,
        owner: PageId,
        background: Background<Shell>,
    ) -> Self {
        Self {
            server,
            today: Today::at(now),
            shelves: HashMap::new(),
            settled: HashSet::new(),
            failed: HashSet::new(),
            featured: None,
            featured_on: None,
            random_on: None,
            card: FeaturedCard::new(owner, background),
            rediscover: Vec::new(),
            on_this_day: Vec::new(),
            mix_sources: Vec::new(),
            mixes: Vec::new(),
            fallback_sources: Vec::new(),
            local: LocalMixes::default(),
            row_metrics: [RowMetrics::default(); HomeRow::COUNT],
            cover_revisions: HashMap::new(),
            loading: Vec::new(),
            playing: None,
            mix_loading: Vec::new(),
            mixes_left: 0,
            gave_up: false,
        }
    }

    fn reload_state(&mut self, now: SystemTime) {
        self.today = Today::at(now);
        self.settled.clear();
        self.gave_up = false;
    }

    fn cards(&self) -> impl Iterator<Item = &Card> {
        let similar = self.mixes.iter().map(|mix| &mix.card);
        self.local
            .mixes
            .iter()
            .chain(similar)
            .chain(&self.local.on_repeat)
    }

    pub(in crate::shell) fn albums(&self) -> impl Iterator<Item = &Album> {
        self.featured
            .iter()
            .chain(self.shelves.values().flatten())
            .chain(
                self.on_this_day
                    .iter()
                    .map(|anniversary| &anniversary.album),
            )
    }

    fn expected_cards(&self) -> usize {
        let loading = self.local.is_loading() || self.mixes_left > 0;
        if self.gave_up || !loading || self.cards().next().is_some() {
            return 0;
        }
        self.fallback_sources.len()
    }

    pub(in crate::shell) fn featured_cover(&self) -> Option<&CoverArtId> {
        self.featured.as_ref()?.cover_art.as_ref()
    }

    #[cfg(test)]
    pub(super) fn featured_id(&self) -> Option<&loom_domain::AlbumId> {
        self.featured.as_ref().map(|album| &album.id)
    }

    #[cfg(test)]
    pub(super) fn shelf_ids(&self, kind: HomeShelf) -> Vec<String> {
        let albums = self.shelves.get(&kind).map_or_default(Vec::as_slice);
        albums.iter().map(|album| album.id.to_string()).collect()
    }

    #[cfg(test)]
    pub(super) fn mix_count(&self) -> usize {
        self.cards().count()
    }

    #[cfg(test)]
    pub(in crate::shell) fn card_colors(&self) -> Option<rune::Image> {
        self.card.image()
    }

    fn nothing_to_show(&self) -> Option<&'static str> {
        if self.settled.len() < HomeShelf::ALL.len() {
            None
        } else if self.failed.is_empty() {
            Some(EMPTY_LIBRARY)
        } else {
            Some(LOAD_FAILED)
        }
    }

    fn cover_revision(&self, area: &'static str) -> u64 {
        self.cover_revisions.get(area).copied().unwrap_or_default()
    }

    fn bump_cover(&mut self, area: &'static str) {
        let entry = self.cover_revisions.entry(area).or_insert(0);
        *entry += 1;
    }

    fn finish_shelf(&mut self, kind: HomeShelf, result: Result<Vec<Album>, SubsonicError>) {
        match result {
            Ok(mut albums) => {
                self.failed.remove(&kind);
                if kind == HomeShelf::HighestRated {
                    albums.retain(|album| album.rating != Rating::Unrated);
                }
                if kind == HomeShelf::MostPlayed {
                    self.fallback_sources = mix_sources(&albums);
                }
                if kind == HomeShelf::RecentlyPlayed {
                    recent::most_recent_first(&mut albums);
                }
                let shown = self.shelves.get(&kind).map_or_default(Vec::as_slice);
                let changed = shown != albums;
                if changed && kind == HomeShelf::RecentlyPlayed && !albums.is_empty() {
                    self.bump_cover(recent::ROW_PREFIX);
                }
                if albums.is_empty() {
                    self.shelves.remove(&kind);
                } else if changed {
                    self.shelves.insert(kind, albums);
                }
                if changed
                    && let Some(discovery) = DiscoveryShelf::ALL
                        .into_iter()
                        .find(|shelf| shelf.source() == Some(kind))
                {
                    self.bump_cover(discovery.tile_prefix());
                }
            }
            Err(error) => {
                tracing::warn!(%error, ?kind, "could not load a home shelf");
                self.failed.insert(kind);
            }
        }
        self.settled.insert(kind);
        if FEATURED_SOURCES
            .iter()
            .all(|source| self.settled.contains(source))
        {
            self.choose_featured();
        }
    }

    fn choose_featured(&mut self) {
        let day = FeaturedDay {
            today: self.today.now.date(),
            now: self.today.now.timestamp(),
            server: &self.server,
        };
        let favorites = self
            .shelves
            .get(&HomeShelf::Starred)
            .into_iter()
            .flatten()
            .chain(
                self.shelves
                    .get(&HomeShelf::HighestRated)
                    .into_iter()
                    .flatten(),
            );
        let forgotten = forgotten_favorites(favorites, &day);
        if self.featured_on != Some(day.today) {
            let fallback = self
                .shelves
                .get(&HomeShelf::Random)
                .map_or_default(Vec::as_slice);
            let featured = featured_album(&forgotten, fallback, &day);
            let complete = FEATURED_SOURCES
                .iter()
                .all(|source| !self.failed.contains(source));
            self.featured_on = (complete && featured.is_some()).then_some(day.today);
            if featured != self.featured {
                self.featured = featured;
                self.bump_cover(featured::FEATURED_ID);
            }
        }
        let featured_id = self.featured.as_ref().map(|album| album.id.clone());
        let rediscover: Vec<Album> = forgotten
            .into_iter()
            .filter(|album| Some(&album.id) != featured_id.as_ref())
            .collect();
        if rediscover != self.rediscover {
            self.rediscover = rediscover;
            self.bump_cover(DiscoveryShelf::Rediscover.tile_prefix());
        }
    }

    pub(super) fn show_albums(&mut self, albums: &[Album]) {
        let today = anniversaries(albums, self.today.now.date());
        if today != self.on_this_day {
            self.on_this_day = today;
            self.bump_cover(on_this_day::TILE_PREFIX);
        }
        let gone = self
            .featured
            .as_ref()
            .is_some_and(|featured| albums.iter().all(|album| album.id != featured.id));
        if gone {
            self.forget_featured();
            self.choose_featured();
        }
    }

    pub(in crate::shell) fn forget_featured(&mut self) {
        self.featured = None;
        self.featured_on = None;
    }

    pub(super) fn restore(
        &mut self,
        shelves: HashMap<HomeShelf, Dated<Vec<Album>>>,
        featured: Option<Dated<Album>>,
    ) {
        let today = self.today.now.date();
        if let Some(featured) = featured.filter(|featured| featured.day == today) {
            self.featured = Some(featured.value);
            self.featured_on = Some(today);
        }
        for (kind, albums) in shelves {
            if kind == HomeShelf::Random {
                if albums.day != today {
                    continue;
                }
                self.random_on = Some(today);
            }
            self.finish_shelf(kind, Ok(albums.value));
        }
    }

    fn take_restored_random(&mut self) -> bool {
        self.random_on.take() == Some(self.today.now.date())
    }

    fn featured_today(&self) -> Option<Dated<Album>> {
        Some(Dated {
            day: self.featured_on?,
            value: self.featured.clone()?,
        })
    }

    pub(super) fn give_up(&mut self) {
        self.gave_up = true;
        for kind in HomeShelf::ALL {
            if self.settled.insert(kind) {
                self.failed.insert(kind);
            }
        }
    }

    fn start_mixes(&mut self, sources: Vec<MixSource>) -> bool {
        if sources == self.mix_sources {
            return false;
        }
        self.mixes.clear();
        self.mixes_left = sources.len();
        self.mix_sources = sources;
        self.bump_cover(made_for_you::CARD_PREFIX);
        true
    }

    fn finish_mix(&mut self, result: Result<Option<Mix>, SubsonicError>) {
        self.mixes_left = self.mixes_left.saturating_sub(1);
        let mix = match result {
            Ok(Some(mix)) => mix,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "could not load a mix for the home page");
                return;
            }
        };
        if self.local.is_ready() || !self.mix_sources.contains(&mix.source) {
            return;
        }
        self.mixes.push(mix);
        let order = &self.mix_sources;
        self.mixes
            .sort_by_key(|mix| order.iter().position(|source| *source == mix.source));
        self.bump_cover(made_for_you::CARD_PREFIX);
    }
}
