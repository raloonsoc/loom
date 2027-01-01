use crate::error::InvalidRow;

const ITEM_SEPARATOR: char = '\u{1f}';
const FIELD_SEPARATOR: char = '\u{1e}';

fn without_separators(text: &str) -> String {
    text.replace([ITEM_SEPARATOR, FIELD_SEPARATOR], "")
}

pub(super) fn join<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<String> {
    joined(texts.into_iter().map(without_separators))
}

pub(super) fn split<T>(joined: Option<&str>, read: impl Fn(&str) -> T) -> Vec<T> {
    let Some(joined) = joined else {
        return Vec::new();
    };
    joined.split(ITEM_SEPARATOR).map(read).collect()
}

pub(super) fn join_pairs<'a>(pairs: impl IntoIterator<Item = (String, &'a str)>) -> Option<String> {
    joined(pairs.into_iter().map(|(first, second)| {
        format!(
            "{}{FIELD_SEPARATOR}{}",
            without_separators(&first),
            without_separators(second)
        )
    }))
}

pub(super) fn split_pairs<T>(
    joined: Option<&str>,
    read: impl Fn(&str, &str) -> Result<T, InvalidRow>,
) -> Result<Vec<T>, InvalidRow> {
    let Some(joined) = joined else {
        return Ok(Vec::new());
    };
    joined
        .split(ITEM_SEPARATOR)
        .map(|pair| {
            let (first, second) = pair.split_once(FIELD_SEPARATOR).unwrap_or(("", pair));
            read(first, second)
        })
        .collect()
}

pub(super) fn join_records<'a, const FIELDS: usize>(
    records: impl IntoIterator<Item = [&'a str; FIELDS]>,
) -> Option<String> {
    joined(records.into_iter().map(|fields| {
        fields
            .map(without_separators)
            .join(&FIELD_SEPARATOR.to_string())
    }))
}

pub(super) fn split_records<T>(
    joined: Option<&str>,
    read: impl Fn(&[&str]) -> Result<T, InvalidRow>,
) -> Result<Vec<T>, InvalidRow> {
    let Some(joined) = joined else {
        return Ok(Vec::new());
    };
    joined
        .split(ITEM_SEPARATOR)
        .map(|record| read(&record.split(FIELD_SEPARATOR).collect::<Vec<_>>()))
        .collect()
}

fn joined(items: impl Iterator<Item = String>) -> Option<String> {
    items.reduce(|mut joined, item| {
        joined.push(ITEM_SEPARATOR);
        joined.push_str(&item);
        joined
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_text_and_one_empty_text_are_different() {
        assert_eq!(split(join([]).as_deref(), str::to_owned), [] as [String; 0]);
        assert_eq!(split(join([""]).as_deref(), str::to_owned), [""]);
        assert_eq!(
            split(join(["Folk, Rock", "Jazz"]).as_deref(), str::to_owned),
            ["Folk, Rock", "Jazz"]
        );
    }

    #[test]
    fn a_text_with_a_separator_does_not_become_two() {
        assert_eq!(
            split(join(["Folk\u{1f}Rock"]).as_deref(), str::to_owned),
            ["FolkRock"]
        );
    }
}
