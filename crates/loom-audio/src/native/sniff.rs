use loom_domain::SpatialContainer;

pub(super) const SNIFF_LENGTH: usize = 12;

const MP4_BOX: &[u8] = b"ftyp";
const M4A_BRAND: &[u8] = b"M4A ";
const BOX_NAME_OFFSET: usize = 4;
const BRAND_OFFSET: usize = 8;
const FLAC_MARKER: &[u8] = b"fLaC";
const WAVE_MARKER: &[u8] = b"RIFF";
const AIFF_MARKER: &[u8] = b"FORM";
const CAF_MARKER: &[u8] = b"caff";
const DOLBY_SYNC_WORD: &[u8] = &[0x0B, 0x77];
const BSID_OFFSET: usize = 5;
const BSID_SHIFT: u8 = 3;
const LAST_AC3_BSID: u8 = 8;

pub(super) fn container(head: &[u8]) -> Option<SpatialContainer> {
    if head.get(BOX_NAME_OFFSET..BRAND_OFFSET) == Some(MP4_BOX) {
        let brand = head.get(BRAND_OFFSET..SNIFF_LENGTH);
        return Some(if brand == Some(M4A_BRAND) {
            SpatialContainer::M4a
        } else {
            SpatialContainer::Mp4
        });
    }
    if head.starts_with(DOLBY_SYNC_WORD) {
        let bsid = head.get(BSID_OFFSET)? >> BSID_SHIFT;
        return Some(if bsid > LAST_AC3_BSID {
            SpatialContainer::Eac3
        } else {
            SpatialContainer::Ac3
        });
    }
    [
        (FLAC_MARKER, SpatialContainer::Flac),
        (WAVE_MARKER, SpatialContainer::Wave),
        (AIFF_MARKER, SpatialContainer::Aiff),
        (CAF_MARKER, SpatialContainer::Caf),
    ]
    .into_iter()
    .find(|(marker, _)| head.starts_with(marker))
    .map(|(_, container)| container)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_container_from_the_first_bytes() {
        let cases: [(&[u8], SpatialContainer); 7] = [
            (b"\0\0\0\x20ftypisom", SpatialContainer::Mp4),
            (b"\0\0\0\x20ftypM4A ", SpatialContainer::M4a),
            (
                &[0x0B, 0x77, 0x05, 0xFF, 0x3F, 0x87],
                SpatialContainer::Eac3,
            ),
            (&[0x0B, 0x77, 0x12, 0x34, 0x14, 0x40], SpatialContainer::Ac3),
            (b"fLaC\0\0\0\x22", SpatialContainer::Flac),
            (b"RIFF\0\0\0\0WAVE", SpatialContainer::Wave),
            (b"caff\0\x01\0\0", SpatialContainer::Caf),
        ];

        for (head, expected) in cases {
            assert_eq!(container(head), Some(expected), "{head:?}");
        }
        assert_eq!(container(b"ID3\x04"), None);
        assert_eq!(container(&[]), None);
    }
}
