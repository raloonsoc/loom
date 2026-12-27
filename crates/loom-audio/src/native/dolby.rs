use loom_domain::{ChannelCount, Surround, SurroundKind};

use super::bits::Bits;

const EC3_CONFIGURATION: &[u8] = b"dec3";
const AC3_CONFIGURATION: &[u8] = b"dac3";
const BOX_HEADER_LENGTH: usize = 8;
const MAX_CONFIGURATION_BOX: usize = 64;
const SYNC_WORD: u32 = 0x0B77;
const ID3_MARKER: &[u8] = b"ID3";
const ID3_HEADER_LENGTH: usize = 10;
const ID3_SIZE_OFFSET: usize = 6;
const ID3_SIZE_BITS: u32 = 7;
const BSID_OFFSET: usize = 5;
const BSID_SHIFT: u8 = 3;
const LAST_AC3_BSID: u8 = 8;
const FIRST_EC3_BSID: u8 = 11;
const LAST_EC3_BSID: u8 = 16;
const MAIN_CHANNELS: [u8; 8] = [2, 1, 2, 3, 3, 4, 4, 5];
const DEPENDENT_LOCATION_CHANNELS: [u8; 9] = [2, 2, 1, 1, 2, 2, 2, 1, 1];
const DEPENDENT_LOCATION_BITS: u32 = 9;
const EXTENSION_BITS: usize = 16;

fn surround(kind: SurroundKind, channels: u8) -> Surround {
    Surround {
        kind,
        channels: ChannelCount::try_from(channels).ok(),
    }
}

fn plus(atmos: bool, channels: u8) -> Surround {
    let kind = if atmos {
        SurroundKind::Atmos
    } else {
        SurroundKind::DolbyDigitalPlus
    };
    surround(kind, channels)
}

pub(super) fn in_container(bytes: &[u8]) -> Option<Surround> {
    bytes
        .windows(EC3_CONFIGURATION.len())
        .enumerate()
        .find_map(|(index, name)| {
            let parse = match name {
                EC3_CONFIGURATION => ec3_configuration,
                AC3_CONFIGURATION => ac3_configuration,
                _ => return None,
            };
            let start = index.checked_sub(BOX_HEADER_LENGTH - name.len())?;
            let size = u32::from_be_bytes(bytes.get(start..index)?.try_into().ok()?);
            let size = usize::try_from(size).ok()?;
            if !(BOX_HEADER_LENGTH..=MAX_CONFIGURATION_BOX).contains(&size) {
                return None;
            }
            parse(bytes.get(start + BOX_HEADER_LENGTH..start + size)?)
        })
}

fn ec3_configuration(payload: &[u8]) -> Option<Surround> {
    let mut bits = Bits::new(payload);
    bits.skip(13)?;
    let independent = bits.read(3)? + 1;
    let mut channels = 0;
    for index in 0..independent {
        bits.skip(2 + 5 + 1 + 1 + 3)?;
        let mode = bits.read(3)?;
        let lfe = u8::from(bits.flag()?);
        bits.skip(3)?;
        let dependent = bits.read(4)?;
        let locations = if dependent > 0 {
            bits.read(DEPENDENT_LOCATION_BITS)?
        } else {
            bits.skip(1)?;
            0
        };
        if index == 0 {
            channels = main_channels(mode)? + lfe + dependent_channels(locations);
        }
    }
    let atmos = bits.remaining() >= EXTENSION_BITS && {
        bits.skip(7)?;
        bits.flag()?
    };
    Some(plus(atmos, channels))
}

fn ac3_configuration(payload: &[u8]) -> Option<Surround> {
    let mut bits = Bits::new(payload);
    bits.skip(2 + 5 + 3)?;
    let mode = bits.read(3)?;
    let lfe = u8::from(bits.flag()?);
    Some(surround(
        SurroundKind::DolbyDigital,
        main_channels(mode)? + lfe,
    ))
}

fn main_channels(mode: u32) -> Option<u8> {
    MAIN_CHANNELS.get(usize::try_from(mode).ok()?).copied()
}

fn dependent_channels(locations: u32) -> u8 {
    DEPENDENT_LOCATION_CHANNELS
        .iter()
        .zip((0..DEPENDENT_LOCATION_BITS).rev())
        .filter(|(_, bit)| locations & (1 << bit) != 0)
        .map(|(channels, _)| channels)
        .sum()
}

pub(super) fn id3_length(bytes: &[u8]) -> usize {
    if !bytes.starts_with(ID3_MARKER) {
        return 0;
    }
    bytes
        .get(ID3_SIZE_OFFSET..ID3_HEADER_LENGTH)
        .map_or(0, |size| {
            ID3_HEADER_LENGTH
                + size.iter().fold(0, |length, &byte| {
                    (length << ID3_SIZE_BITS) | usize::from(byte)
                })
        })
}

pub(super) fn in_syncframe(bytes: &[u8]) -> Option<Surround> {
    let mut bits = Bits::new(bytes);
    if bits.read(16)? != SYNC_WORD {
        return None;
    }
    match bytes.get(BSID_OFFSET)? >> BSID_SHIFT {
        0..=LAST_AC3_BSID => ac3_frame(bits),
        FIRST_EC3_BSID..=LAST_EC3_BSID => ec3_frame(bits),
        _ => None,
    }
}

fn ac3_frame(mut bits: Bits<'_>) -> Option<Surround> {
    bits.skip(16 + 2 + 6 + 5 + 3)?;
    let mode = bits.read(3)?;
    if mode & 1 != 0 && mode != 1 {
        bits.skip(2)?;
    }
    if mode & 4 != 0 {
        bits.skip(2)?;
    }
    if mode == 2 {
        bits.skip(2)?;
    }
    let lfe = u8::from(bits.flag()?);
    Some(surround(
        SurroundKind::DolbyDigital,
        main_channels(mode)? + lfe,
    ))
}

struct FrameHeader {
    stream_type: u32,
    sample_rate_code: u32,
    blocks_code: u32,
    mode: u32,
    lfe: bool,
}

impl FrameHeader {
    fn blocks(&self) -> u32 {
        match self.blocks_code {
            0 => 1,
            1 => 2,
            2 => 3,
            _ => 6,
        }
    }
}

fn ec3_frame(mut bits: Bits<'_>) -> Option<Surround> {
    let stream_type = bits.read(2)?;
    bits.skip(3 + 11)?;
    let sample_rate_code = bits.read(2)?;
    let second = bits.read(2)?;
    let blocks_code = if sample_rate_code == 3 { 3 } else { second };
    let header = FrameHeader {
        stream_type,
        sample_rate_code,
        blocks_code,
        mode: bits.read(3)?,
        lfe: bits.flag()?,
    };
    let channels = main_channels(header.mode)? + u8::from(header.lfe);
    Some(plus(
        extension_flag(&mut bits, &header).unwrap_or(false),
        channels,
    ))
}

fn extension_flag(bits: &mut Bits<'_>, header: &FrameHeader) -> Option<bool> {
    bits.skip(5 + 5)?;
    bits.skip_if(8)?;
    if header.mode == 0 {
        bits.skip(5)?;
        bits.skip_if(8)?;
    }
    if header.stream_type == 1 {
        bits.skip_if(16)?;
    }
    if bits.flag()? {
        mixing_metadata(bits, header)?;
    }
    if bits.flag()? {
        informational_metadata(bits, header)?;
    }
    if header.stream_type == 0 && header.blocks_code != 3 {
        bits.skip(1)?;
    }
    if header.stream_type == 2 && (header.blocks_code == 3 || bits.flag()?) {
        bits.skip(6)?;
    }
    if !bits.flag()? {
        return Some(false);
    }
    bits.skip(6)?;
    let reserved = bits.read(7)?;
    let flag = bits.flag()?;
    Some(reserved == 0 && flag)
}

fn mixing_metadata(bits: &mut Bits<'_>, header: &FrameHeader) -> Option<()> {
    let mode = header.mode;
    if mode > 2 {
        bits.skip(2)?;
    }
    if mode & 1 != 0 && mode > 2 {
        bits.skip(3 + 3)?;
    }
    if mode & 4 != 0 {
        bits.skip(3 + 3)?;
    }
    if header.lfe {
        bits.skip_if(5)?;
    }
    if header.stream_type != 0 {
        return Some(());
    }
    bits.skip_if(6)?;
    if mode == 0 {
        bits.skip_if(6)?;
    }
    bits.skip_if(6)?;
    match bits.read(2)? {
        1 => bits.skip(5)?,
        2 => bits.skip(12)?,
        3 => {
            let length = bits.read(5)?;
            bits.skip((length + 2) * 8)?;
        }
        _ => {}
    }
    if mode < 2 {
        bits.skip_if(14)?;
        if mode == 0 {
            bits.skip_if(14)?;
        }
    }
    if bits.flag()? {
        if header.blocks_code == 0 {
            bits.skip(5)?;
        } else {
            for _ in 0..header.blocks() {
                bits.skip_if(5)?;
            }
        }
    }
    Some(())
}

fn informational_metadata(bits: &mut Bits<'_>, header: &FrameHeader) -> Option<()> {
    bits.skip(3 + 1 + 1)?;
    if header.mode == 2 {
        bits.skip(2 + 2)?;
    }
    if header.mode >= 6 {
        bits.skip(2)?;
    }
    bits.skip_if(8)?;
    if header.mode == 0 {
        bits.skip_if(8)?;
    }
    if header.sample_rate_code < 3 {
        bits.skip(1)?;
    }
    Some(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in super::super) fn packed(fields: &[(u32, u32)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut used = 0;
        for &(value, width) in fields {
            for bit in (0..width).rev() {
                if used % 8 == 0 {
                    bytes.push(0);
                }
                let set = u8::from((value >> bit) & 1 == 1);
                if let Some(last) = bytes.last_mut() {
                    *last |= set << (7 - used % 8);
                }
                used += 1;
            }
        }
        bytes
    }

    fn boxed(name: &[u8], payload: &[u8]) -> Vec<u8> {
        let size = u32::try_from(BOX_HEADER_LENGTH + payload.len()).unwrap_or(u32::MAX);
        [&size.to_be_bytes(), name, payload].concat()
    }

    fn dec3(extension: &[(u32, u32)]) -> Vec<u8> {
        let mut fields = vec![
            (768, 13),
            (0, 3),
            (0, 2),
            (16, 5),
            (0, 2),
            (0, 3),
            (7, 3),
            (1, 1),
            (0, 3),
            (0, 4),
            (0, 1),
        ];
        fields.extend_from_slice(extension);
        boxed(EC3_CONFIGURATION, &packed(&fields))
    }

    pub(in super::super) fn ec3_syncframe(addbsi: Option<u32>) -> Vec<u8> {
        let mut fields = vec![
            (SYNC_WORD, 16),
            (0, 2),
            (0, 3),
            (1535, 11),
            (0, 2),
            (3, 2),
            (7, 3),
            (1, 1),
            (16, 5),
            (27, 5),
            (0, 1),
            (1, 1),
            (1, 2),
            (2, 3),
            (2, 3),
            (4, 3),
            (4, 3),
            (1, 1),
            (10, 5),
            (0, 1),
            (0, 1),
            (0, 2),
            (0, 1),
            (1, 1),
            (0, 3),
            (0, 2),
            (0, 2),
            (0, 1),
            (0, 1),
        ];
        match addbsi {
            Some(flag) => {
                fields.extend_from_slice(&[(1, 1), (1, 6), (0, 7), (flag, 1), (16, 8)]);
            }
            None => fields.push((0, 1)),
        }
        fields.push((0, 32));
        packed(&fields)
    }

    #[test]
    fn a_configuration_box_with_the_extension_flag_is_atmos() {
        let file = [vec![0; 40], dec3(&[(0, 7), (1, 1), (16, 8)]), vec![0; 40]].concat();

        assert_eq!(in_container(&file), Some(surround(SurroundKind::Atmos, 6)));
    }

    #[test]
    fn a_configuration_box_without_the_flag_is_dolby_digital_plus() {
        for extension in [&[][..], &[(0, 7), (0, 1), (0, 8)][..]] {
            assert_eq!(
                in_container(&dec3(extension)),
                Some(surround(SurroundKind::DolbyDigitalPlus, 6))
            );
        }
    }

    #[test]
    fn dependent_substreams_add_their_channels() {
        let payload = packed(&[
            (1024, 13),
            (0, 3),
            (0, 2),
            (16, 5),
            (0, 2),
            (0, 3),
            (7, 3),
            (1, 1),
            (0, 3),
            (1, 4),
            (0b0_1000_0000, 9),
        ]);

        assert_eq!(
            in_container(&boxed(EC3_CONFIGURATION, &payload)),
            Some(surround(SurroundKind::DolbyDigitalPlus, 8))
        );
    }

    #[test]
    fn an_ac3_configuration_box_is_dolby_digital() {
        let payload = packed(&[(0, 2), (8, 5), (0, 3), (7, 3), (1, 1), (15, 5), (0, 5)]);

        assert_eq!(
            in_container(&boxed(AC3_CONFIGURATION, &payload)),
            Some(surround(SurroundKind::DolbyDigital, 6))
        );
    }

    #[test]
    fn a_configuration_name_without_a_plausible_box_is_ignored() {
        let noise = [&[0xAB; 4][..], EC3_CONFIGURATION, &[0xFF; 16]].concat();

        assert_eq!(in_container(&noise), None);
        assert_eq!(in_container(EC3_CONFIGURATION), None);
    }

    #[test]
    fn a_syncframe_carries_atmos_only_with_the_extension_flag() {
        assert_eq!(
            in_syncframe(&ec3_syncframe(Some(1))),
            Some(surround(SurroundKind::Atmos, 6))
        );
        for addbsi in [Some(0), None] {
            assert_eq!(
                in_syncframe(&ec3_syncframe(addbsi)),
                Some(surround(SurroundKind::DolbyDigitalPlus, 6)),
                "{addbsi:?}"
            );
        }
    }

    #[test]
    fn an_ac3_syncframe_is_dolby_digital() {
        let frame = packed(&[
            (SYNC_WORD, 16),
            (0, 16),
            (0, 2),
            (20, 6),
            (8, 5),
            (0, 3),
            (7, 3),
            (0, 2),
            (0, 2),
            (1, 1),
            (0, 16),
        ]);

        assert_eq!(
            in_syncframe(&frame),
            Some(surround(SurroundKind::DolbyDigital, 6))
        );
    }

    #[test]
    fn measures_an_id3_tag_before_the_first_frame() {
        let tag = [&b"ID3\x04\x00\x00"[..], &[0, 0, 1, 1]].concat();

        assert_eq!(id3_length(&tag), 10 + 129);
        assert_eq!(id3_length(&ec3_syncframe(None)), 0);
    }
}
