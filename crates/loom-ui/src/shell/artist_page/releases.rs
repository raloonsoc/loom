use loom_domain::{Album, ReleaseType};

const SEPARATOR: &str = " · ";

struct Noun {
    one: &'static str,
    many: &'static str,
}

const ALBUM: Noun = Noun {
    one: "album",
    many: "albums",
};
const SINGLE: Noun = Noun {
    one: "single",
    many: "singles",
};
const EP: Noun = Noun {
    one: "EP",
    many: "EPs",
};
const SINGLE_OR_EP: Noun = Noun {
    one: "singles & EPs",
    many: "singles & EPs",
};

impl Noun {
    fn counted(&self, count: usize) -> Option<String> {
        let noun = if count == 1 { self.one } else { self.many };
        (count > 0).then(|| format!("{count} {noun}"))
    }
}

pub(super) fn counted(albums: &[Album]) -> String {
    let eps = albums
        .iter()
        .filter(|album| album.metadata.release_types.contains(&ReleaseType::Ep))
        .count();
    let short = albums.iter().filter(|album| album.is_short()).count();
    let short_noun = match (eps, short - eps) {
        (0, _) => SINGLE,
        (_, 0) => EP,
        _ => SINGLE_OR_EP,
    };
    [
        ALBUM.counted(albums.len() - short),
        short_noun.counted(short),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(SEPARATOR)
}
