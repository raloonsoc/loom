use ureq::http::{
    HeaderMap, StatusCode,
    header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE},
};

use super::StreamError;

const BYTES_UNIT: &str = "bytes";
const UNIT_SEPARATOR: char = ' ';
const RANGE_SEPARATOR: char = '-';
const LENGTH_SEPARATOR: char = '/';
const UNKNOWN_LENGTH: &str = "*";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ByteOffset(pub u64);

impl ByteOffset {
    pub const START: Self = Self(0);

    pub(super) fn range_header(self) -> Option<String> {
        (self != Self::START).then(|| format!("{BYTES_UNIT}={}{RANGE_SEPARATOR}", self.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seekability {
    Bytes { length: u64 },
    Unsupported,
}

pub(super) fn negotiate(
    status: StatusCode,
    headers: &HeaderMap,
    offset: ByteOffset,
) -> Result<Seekability, StreamError> {
    match (offset == ByteOffset::START, status) {
        (true, StatusCode::OK) => Ok(advertised(headers)),
        (false, StatusCode::PARTIAL_CONTENT) => served(headers, offset),
        (false, StatusCode::OK) => Err(StreamError::RangeIgnored),
        (_, unexpected) => Err(StreamError::HttpStatus(unexpected.as_u16())),
    }
}

fn advertised(headers: &HeaderMap) -> Seekability {
    let accepts_bytes = header_text(headers, &ACCEPT_RANGES)
        .is_some_and(|units| units.eq_ignore_ascii_case(BYTES_UNIT));
    let length = header_text(headers, &CONTENT_LENGTH).and_then(|text| text.parse().ok());
    match (accepts_bytes, length) {
        (true, Some(length)) => Seekability::Bytes { length },
        _ => Seekability::Unsupported,
    }
}

fn served(headers: &HeaderMap, offset: ByteOffset) -> Result<Seekability, StreamError> {
    let content_range =
        header_text(headers, &CONTENT_RANGE).ok_or(StreamError::UnexpectedContentRange)?;
    let (unit, range) = content_range
        .split_once(UNIT_SEPARATOR)
        .ok_or(StreamError::UnexpectedContentRange)?;
    let (span, total) = range
        .split_once(LENGTH_SEPARATOR)
        .ok_or(StreamError::UnexpectedContentRange)?;
    let start = span
        .split_once(RANGE_SEPARATOR)
        .and_then(|(start, _)| start.parse().ok())
        .map(ByteOffset);
    if !unit.eq_ignore_ascii_case(BYTES_UNIT) || start != Some(offset) {
        return Err(StreamError::UnexpectedContentRange);
    }
    if total == UNKNOWN_LENGTH {
        return Ok(Seekability::Unsupported);
    }
    total
        .parse()
        .map(|length| Seekability::Bytes { length })
        .map_err(|_| StreamError::UnexpectedContentRange)
}

fn header_text<'a>(
    headers: &'a HeaderMap,
    name: &ureq::http::header::HeaderName,
) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
}

#[cfg(test)]
mod tests {
    use ureq::http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE},
    };

    use super::{ByteOffset, Seekability, negotiate};
    use crate::StreamError;

    fn headers(pairs: &[(ureq::http::header::HeaderName, &'static str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| (name.clone(), HeaderValue::from_static(value)))
            .collect()
    }

    #[test]
    fn requests_no_range_from_the_start() {
        assert_eq!(ByteOffset::START.range_header(), None);
        assert_eq!(
            ByteOffset(512).range_header().as_deref(),
            Some("bytes=512-")
        );
    }

    #[test]
    fn seeks_by_bytes_when_ranges_and_length_are_advertised() {
        let advertised = headers(&[(ACCEPT_RANGES, "bytes"), (CONTENT_LENGTH, "4096")]);

        assert_eq!(
            negotiate(StatusCode::OK, &advertised, ByteOffset::START),
            Ok(Seekability::Bytes { length: 4096 })
        );
    }

    #[test]
    fn cannot_seek_without_an_accept_ranges_header() {
        let unadvertised = headers(&[(CONTENT_LENGTH, "4096")]);

        assert_eq!(
            negotiate(StatusCode::OK, &unadvertised, ByteOffset::START),
            Ok(Seekability::Unsupported)
        );
    }

    #[test]
    fn cannot_seek_when_ranges_are_explicitly_refused() {
        let refused = headers(&[(ACCEPT_RANGES, "none"), (CONTENT_LENGTH, "4096")]);

        assert_eq!(
            negotiate(StatusCode::OK, &refused, ByteOffset::START),
            Ok(Seekability::Unsupported)
        );
    }

    #[test]
    fn cannot_seek_without_a_known_length() {
        let unbounded = headers(&[(ACCEPT_RANGES, "bytes")]);

        assert_eq!(
            negotiate(StatusCode::OK, &unbounded, ByteOffset::START),
            Ok(Seekability::Unsupported)
        );
    }

    #[test]
    fn takes_the_total_length_from_a_partial_response() {
        let partial = headers(&[(CONTENT_RANGE, "bytes 100-4095/4096")]);

        assert_eq!(
            negotiate(StatusCode::PARTIAL_CONTENT, &partial, ByteOffset(100)),
            Ok(Seekability::Bytes { length: 4096 })
        );
    }

    #[test]
    fn cannot_seek_a_partial_response_of_unknown_length() {
        let partial = headers(&[(CONTENT_RANGE, "bytes 100-4095/*")]);

        assert_eq!(
            negotiate(StatusCode::PARTIAL_CONTENT, &partial, ByteOffset(100)),
            Ok(Seekability::Unsupported)
        );
    }

    #[test]
    fn detects_a_server_that_ignores_the_range() {
        assert_eq!(
            negotiate(StatusCode::OK, &HeaderMap::new(), ByteOffset(100)),
            Err(StreamError::RangeIgnored)
        );
    }

    #[test]
    fn rejects_a_partial_response_for_another_offset() {
        let partial = headers(&[(CONTENT_RANGE, "bytes 0-4095/4096")]);

        assert_eq!(
            negotiate(StatusCode::PARTIAL_CONTENT, &partial, ByteOffset(100)),
            Err(StreamError::UnexpectedContentRange)
        );
    }

    #[test]
    fn rejects_a_partial_response_without_a_content_range() {
        assert_eq!(
            negotiate(
                StatusCode::PARTIAL_CONTENT,
                &HeaderMap::new(),
                ByteOffset(100)
            ),
            Err(StreamError::UnexpectedContentRange)
        );
    }

    #[test]
    fn rejects_an_unrequested_partial_response() {
        assert_eq!(
            negotiate(
                StatusCode::PARTIAL_CONTENT,
                &HeaderMap::new(),
                ByteOffset::START
            ),
            Err(StreamError::HttpStatus(206))
        );
    }
}
