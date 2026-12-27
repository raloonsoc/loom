use loom_domain::{SpatialContainer, Surround};

use super::dolby::{id3_length, in_container, in_syncframe};

const BOX_OVERLAP: usize = 64;
const MAX_FRAME_LENGTH: usize = 4 * 1024;
const MAX_LEADING_BYTES: usize = 8 * 1024 * 1024;

enum Reading {
    Boxes(Vec<u8>),
    FirstFrame(Vec<u8>),
    Done,
}

pub(super) struct Probe {
    reading: Reading,
}

impl Probe {
    pub(super) fn new(container: SpatialContainer, offset: u64) -> Self {
        let reading = match container {
            SpatialContainer::Mp4 | SpatialContainer::M4a => Reading::Boxes(Vec::new()),
            SpatialContainer::Eac3 | SpatialContainer::Ac3 if offset == 0 => {
                Reading::FirstFrame(Vec::new())
            }
            _ => Reading::Done,
        };
        Self { reading }
    }

    pub(super) fn observe(&mut self, chunk: &[u8]) -> Option<Surround> {
        match &mut self.reading {
            Reading::Boxes(window) => {
                window.extend_from_slice(chunk);
                let found = in_container(window);
                let stale = window.len().saturating_sub(BOX_OVERLAP);
                window.drain(..stale);
                if found.is_some() {
                    self.reading = Reading::Done;
                }
                found
            }
            Reading::FirstFrame(head) => {
                head.extend_from_slice(chunk);
                let needed = id3_length(head).saturating_add(MAX_FRAME_LENGTH);
                if needed > MAX_LEADING_BYTES {
                    self.reading = Reading::Done;
                    return None;
                }
                if head.len() < needed {
                    return None;
                }
                self.finish()
            }
            Reading::Done => None,
        }
    }

    pub(super) fn finish(&mut self) -> Option<Surround> {
        let Reading::FirstFrame(head) = &self.reading else {
            return None;
        };
        let found = head.get(id3_length(head)..).and_then(in_syncframe);
        self.reading = Reading::Done;
        found
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::SurroundKind;

    use super::super::dolby::tests::ec3_syncframe;
    use super::*;

    fn kinds(container: SpatialContainer, offset: u64, chunks: &[&[u8]]) -> Vec<SurroundKind> {
        let mut probe = Probe::new(container, offset);
        let mut found: Vec<_> = chunks
            .iter()
            .filter_map(|chunk| probe.observe(chunk))
            .collect();
        found.extend(probe.finish());
        found.into_iter().map(|surround| surround.kind).collect()
    }

    #[test]
    fn finds_a_configuration_box_split_across_two_chunks() {
        let file = [
            &[0_u8; 100][..],
            &[0, 0, 0, 16],
            b"dec3",
            &[0x18, 0x00, 0x20, 0x0F, 0x00, 0x00, 0x01, 0x10],
        ]
        .concat();
        let (first, second) = file.split_at(106);

        assert_eq!(
            kinds(SpatialContainer::Mp4, 0, &[first, second]),
            [SurroundKind::DolbyDigitalPlus]
        );
    }

    #[test]
    fn reads_the_first_frame_of_a_raw_stream_that_starts_at_zero() {
        let frame = ec3_syncframe(Some(1));
        let (first, second) = frame.split_at(2);

        assert_eq!(
            kinds(SpatialContainer::Eac3, 0, &[first, second]),
            [SurroundKind::Atmos]
        );
        assert_eq!(kinds(SpatialContainer::Eac3, 4_096, &[&frame]), []);
        assert_eq!(kinds(SpatialContainer::Flac, 0, &[&frame]), []);
    }

    #[test]
    fn skips_a_leading_id3_tag() {
        let tagged = [
            &b"ID3\x04\x00\x00"[..],
            &[0, 0, 0, 4],
            &[0; 4],
            &ec3_syncframe(None),
        ]
        .concat();

        assert_eq!(
            kinds(SpatialContainer::Eac3, 0, &[&tagged]),
            [SurroundKind::DolbyDigitalPlus]
        );
    }
}
