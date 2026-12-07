const LAST_FM_READ_MORE: &str = "Read more on Last.fm";
const TAG_START: char = '<';
const TAG_END: char = '>';
const ENTITY_START: char = '&';
const ENTITY_END: char = ';';
const NUMERIC_ENTITY: char = '#';
const HEX_PREFIXES: [char; 2] = ['x', 'X'];
const HEX_RADIX: u32 = 16;
const MAX_ENTITY_LENGTH: usize = 10;
const NAMED_ENTITIES: [(&str, char); 10] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", ' '),
    ("ndash", '–'),
    ("mdash", '—'),
    ("hellip", '…'),
    ("eacute", 'é'),
];

pub(crate) fn plain_text(html: &str) -> String {
    let text = decode_entities(&without_tags(html));
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");

    words
        .strip_suffix(LAST_FM_READ_MORE)
        .unwrap_or(&words)
        .trim_end()
        .to_owned()
}

fn without_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    for character in html.chars() {
        match (in_tag, character) {
            (false, TAG_START) => {
                in_tag = true;
                text.push(' ');
            }
            (true, TAG_END) => in_tag = false,
            (false, character) => text.push(character),
            (true, _) => {}
        }
    }
    text
}

fn decode_entities(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(ENTITY_START) {
        decoded.push_str(&rest[..start]);
        let candidate = &rest[start + ENTITY_START.len_utf8()..];
        let entity = candidate
            .find(ENTITY_END)
            .filter(|end| *end <= MAX_ENTITY_LENGTH)
            .and_then(|end| Some((entity(&candidate[..end])?, end)));
        if let Some((character, end)) = entity {
            decoded.push(character);
            rest = &candidate[end + ENTITY_END.len_utf8()..];
        } else {
            decoded.push(ENTITY_START);
            rest = candidate;
        }
    }
    decoded.push_str(rest);
    decoded
}

fn entity(name: &str) -> Option<char> {
    let Some(number) = name.strip_prefix(NUMERIC_ENTITY) else {
        return NAMED_ENTITIES
            .iter()
            .find_map(|(entity, character)| (*entity == name).then_some(*character));
    };
    let code = match number.strip_prefix(HEX_PREFIXES) {
        Some(hex) => u32::from_str_radix(hex, HEX_RADIX).ok()?,
        None => number.parse().ok()?,
    };
    char::from_u32(code)
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn removes_tags_and_keeps_their_text() {
        assert_eq!(plain_text("<p>Hello <b>world</b></p>"), "Hello world");
    }

    #[test]
    fn decodes_named_and_numeric_entities() {
        assert_eq!(
            plain_text("Simon &amp; Garfunkel &quot;live&quot; &#39;71 &#x2014; caf&eacute;"),
            "Simon & Garfunkel \"live\" '71 — café"
        );
    }

    #[test]
    fn keeps_an_unknown_entity_as_written() {
        assert_eq!(plain_text("a &bogus; b"), "a &bogus; b");
    }

    #[test]
    fn drops_the_trailing_last_fm_link() {
        let biography = "A singer. <a target='_blank' href=\"https://www.last.fm/music/X\" rel=\"nofollow\">Read more on Last.fm</a>";

        assert_eq!(plain_text(biography), "A singer.");
    }

    #[test]
    fn collapses_whitespace_and_line_breaks() {
        assert_eq!(plain_text("One<br/>\n  two\t three  "), "One two three");
    }

    #[test]
    fn reads_markup_without_text_as_empty() {
        assert_eq!(plain_text(" <a href=\"x\"></a> "), "");
    }
}
