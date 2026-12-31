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

use loom_domain::{Album, CoverArtId, HomeShelf, Rating, ServerId};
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
    card: FeaturedCard,
    rediscover: Vec<Album>,
    catalog: Option<Vec<Album>>,
    on_this_day: Vec<Anniversary>,
    mix_sources: Vec<MixSource>,
    mixes: Vec<Mix>,
    fallback_sources: Vec<MixSource>,
    local: LocalMixes,
    row_metrics: [RowMetrics; HomeRow::COUNT],
    cover_revisions: HashMap<&'static str, u64>,
    loading: Vec<Task>,
    playing: Option<Task>,
    catalog_loading: Option<Task>,
    mix_loading: Vec<Task>,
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
            card: FeaturedCard::new(owner, background),
            rediscover: Vec::new(),
            catalog: None,
            on_this_day: Vec::new(),
            mix_sources: Vec::new(),
            mixes: Vec::new(),
            fallback_sources: Vec::new(),
            local: LocalMixes::default(),
            row_metrics: [RowMetrics::default(); HomeRow::COUNT],
            cover_revisions: HashMap::new(),
            loading: Vec::new(),
            playing: None,
            catalog_loading: None,
            mix_loading: Vec::new(),
        }
    }

    fn reload_state(&mut self, now: SystemTime) {
        self.today = Today::at(now);
        self.settled.clear();
    }

    fn cards(&self) -> impl Iterator<Item = &Card> {
        let similar = self.mixes.iter().map(|mix| &mix.card);
        self.local
            .mixes
            .iter()
            .chain(similar)
            .chain(&self.local.on_repeat)
    }

    pub(in crate::shell) fn featured_cover(&self) -> Option<&CoverArtId> {
        self.featured.as_ref()?.cover_art.as_ref()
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
                if albums.is_empty() {
                    self.shelves.remove(&kind);
                } else {
                    if kind == HomeShelf::RecentlyPlayed {
                        recent::most_recent_first(&mut albums);
                        self.bump_cover(recent::ROW_PREFIX);
                    }
                    self.shelves.insert(kind, albums);
                }
                if let Some(discovery) = DiscoveryShelf::ALL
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
        let fallback = self
            .shelves
            .get(&HomeShelf::Random)
            .map_or_default(Vec::as_slice);
        self.featured = featured_album(&forgotten, fallback, &day);
        let featured_id = self.featured.as_ref().map(|album| album.id.clone());
        self.rediscover = forgotten
            .into_iter()
            .filter(|album| Some(&album.id) != featured_id.as_ref())
            .collect();
        self.bump_cover(featured::FEATURED_ID);
        self.bump_cover(DiscoveryShelf::Rediscover.tile_prefix());
    }

    fn prepare_on_this_day(&mut self) -> bool {
        if let Some(catalog) = &self.catalog {
            self.on_this_day = anniversaries(catalog, self.today.now.date());
            self.bump_cover(on_this_day::TILE_PREFIX);
            return false;
        }
        self.catalog_loading.is_none()
    }

    fn finish_catalog(&mut self, result: Result<Vec<Album>, SubsonicError>) {
        self.catalog_loading = None;
        match result {
            Ok(catalog) => {
                self.on_this_day = anniversaries(&catalog, self.today.now.date());
                self.catalog = Some(catalog);
                self.bump_cover(on_this_day::TILE_PREFIX);
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the catalog for on this day");
            }
        }
    }

    fn start_mixes(&mut self, sources: Vec<MixSource>) -> bool {
        if sources == self.mix_sources {
            return false;
        }
        self.mixes.clear();
        self.mix_sources = sources;
        self.bump_cover(made_for_you::CARD_PREFIX);
        true
    }

    fn finish_mix(&mut self, result: Result<Option<Mix>, SubsonicError>) {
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
