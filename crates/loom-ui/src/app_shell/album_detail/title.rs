const FEATURING_MARKERS: [&str; 5] = ["featuring ", "feat. ", "feat ", "ft. ", "ft "];
const BRACKETS: [(char, char); 2] = [('(', ')'), ('[', ']')];

pub(super) fn split_featuring(title: &str) -> (&str, Option<&str>) {
    let trimmed = title.trim_end();
    BRACKETS
        .iter()
        .find_map(|&(open, close)| {
            let inner_end = trimmed.strip_suffix(close)?;
            let start = inner_end.rfind(open)?;
            let artists = featured_artists(&inner_end[start + open.len_utf8()..])?;
            Some((inner_end[..start].trim_end(), Some(artists)))
        })
        .unwrap_or((title, None))
}

fn featured_artists(credit: &str) -> Option<&str> {
    FEATURING_MARKERS.iter().find_map(|marker| {
        let prefix = credit.get(..marker.len())?;
        prefix
            .eq_ignore_ascii_case(marker)
            .then(|| credit[marker.len()..].trim())
            .filter(|artists| !artists.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_trailing_parenthesised_feat() {
        assert_eq!(
            split_featuring("Switchblade (Feat. Ty Dolla $ign)"),
            ("Switchblade", Some("Ty Dolla $ign"))
        );
    }

    #[test]
    fn keeps_inner_parentheses_in_the_title() {
        assert_eq!(
            split_featuring("WDA (Whole Different Animal) (Feat. G-DRAGON)"),
            ("WDA (Whole Different Animal)", Some("G-DRAGON"))
        );
    }

    #[test]
    fn accepts_brackets_and_the_short_form_in_any_case() {
        assert_eq!(
            split_featuring("Song [FT. Someone]"),
            ("Song", Some("Someone"))
        );
        assert_eq!(
            split_featuring("Song (featuring Someone)"),
            ("Song", Some("Someone"))
        );
    }

    #[test]
    fn leaves_titles_without_a_feat_untouched() {
        assert_eq!(split_featuring("Roll"), ("Roll", None));
        assert_eq!(split_featuring("Fear (Remix)"), ("Fear (Remix)", None));
        assert_eq!(split_featuring("Feather (Live)"), ("Feather (Live)", None));
    }
}
