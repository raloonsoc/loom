use std::sync::{Arc, OnceLock};

pub(crate) const COVER_COUNT: usize = 200;
pub(crate) const COVER_SIZE: u32 = 400;
pub(crate) const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
pub(crate) const PNG_DIMENSION_BYTES: usize = 4;

const PNG_BIT_DEPTH_EIGHT: u8 = 8;
const PNG_COLOR_TYPE_INDEXED: u8 = 3;
const PNG_COMPRESSION_DEFLATE: u8 = 0;
const PNG_FILTER_METHOD_DEFAULT: u8 = 0;
const PNG_FILTER_NONE: u8 = 0;
const PNG_INTERLACE_NONE: u8 = 0;
const PNG_CHANNELS_PER_PALETTE_ENTRY: usize = 3;
const PNG_CHUNK_HEADER_BYTES: usize = 8;
const PNG_CHUNK_CRC_BYTES: usize = 4;
const PNG_IHDR_LEN: usize = 13;
const PNG_IHDR_WIDTH_OFFSET: usize = 0;
const PNG_IHDR_HEIGHT_OFFSET: usize = PNG_IHDR_WIDTH_OFFSET + PNG_DIMENSION_BYTES;
const PNG_IHDR_BIT_DEPTH_OFFSET: usize = 8;
const PNG_IHDR_COLOR_TYPE_OFFSET: usize = 9;
const PNG_IHDR_COMPRESSION_OFFSET: usize = 10;
const PNG_IHDR_FILTER_OFFSET: usize = 11;
const PNG_IHDR_INTERLACE_OFFSET: usize = 12;
#[cfg(test)]
pub(crate) const PNG_WIDTH_OFFSET: usize = PNG_SIGNATURE.len() + PNG_CHUNK_HEADER_BYTES;
#[cfg(test)]
pub(crate) const PNG_HEIGHT_OFFSET: usize = PNG_WIDTH_OFFSET + PNG_DIMENSION_BYTES;

const PALETTE_LEVELS: u32 = 8;
const PALETTE_HUES: u32 = 32;
const PALETTE_COLORS: u32 = PALETTE_LEVELS * PALETTE_HUES;
const PALETTE_MAX_LEVEL: u32 = PALETTE_LEVELS - 1;
const HUE_SECTOR_DEGREES: u32 = 60;
const HUE_SECTORS: u32 = 6;
const HUE_STEP_DEGREES: u32 = 11;
const SEED_HUE_MULTIPLIER: u32 = 53;
const DEGREES_PER_TURN: u32 = 360;
const PIXEL_BAND_WIDTH: u32 = 25;
const LEVEL_BAND_HEIGHT: u32 = 50;
const PALETTE_BASE_LEVEL: u32 = 64;
const PALETTE_LEVEL_STRIDE: u32 = 24;
const CHANNEL_MAX: u32 = 255;

const ZLIB_HEADER: [u8; 2] = [0x78, 0x01];
const STORED_BLOCK_LIMIT: usize = 65_535;
const ADLER_BASE: u32 = 65_521;
const ADLER_CHUNK: usize = 5_552;
const STORED_BLOCK_HEADER_BYTES: usize = 5;
const ZLIB_TRAILER_BYTES: usize = 4;
const CRC_INITIAL: u32 = 0xFFFF_FFFF;
const CRC_POLYNOMIAL: u32 = 0xEDB8_8320;
const CRC_TABLE_SIZE: usize = 256;

pub(crate) fn cover_bank() -> Arc<[Arc<[u8]>]> {
    static COVERS: OnceLock<Arc<[Arc<[u8]>]>> = OnceLock::new();
    Arc::clone(COVERS.get_or_init(|| Arc::from(generate_all_covers())))
}

fn generate_all_covers() -> Vec<Arc<[u8]>> {
    (0..COVER_COUNT)
        .map(|index| {
            let seed = u32::try_from(index).unwrap_or(0);
            Arc::from(encode_cover(seed))
        })
        .collect()
}

fn encode_cover(seed: u32) -> Vec<u8> {
    let scanlines = cover_scanlines(seed);
    let palette = cover_palette(seed);
    encode_indexed_png(COVER_SIZE, COVER_SIZE, &palette, &scanlines)
}

fn cover_palette(seed: u32) -> Vec<u8> {
    let capacity = usize::try_from(PALETTE_COLORS).unwrap_or(0) * PNG_CHANNELS_PER_PALETTE_ENTRY;
    let mut palette = Vec::with_capacity(capacity);
    let hue_offset = seed.wrapping_mul(SEED_HUE_MULTIPLIER) % DEGREES_PER_TURN;
    for index in 0..PALETTE_COLORS {
        let level = index % PALETTE_LEVELS;
        let hue_step = index / PALETTE_LEVELS;
        let hue = (hue_offset + hue_step * HUE_STEP_DEGREES) % DEGREES_PER_TURN;
        palette.extend_from_slice(&palette_rgb(hue, level));
    }
    palette
}

fn palette_rgb(hue: u32, level: u32) -> [u8; 3] {
    let sector = (hue / HUE_SECTOR_DEGREES) % HUE_SECTORS;
    let offset = hue % HUE_SECTOR_DEGREES;
    let maximum = PALETTE_BASE_LEVEL + level.min(PALETTE_MAX_LEVEL) * PALETTE_LEVEL_STRIDE;
    let minimum = maximum / 4;
    let span = maximum - minimum;
    let rising = minimum + span * offset / HUE_SECTOR_DEGREES;
    let falling = maximum - span * offset / HUE_SECTOR_DEGREES;
    let (red, green, blue) = match sector {
        0 => (maximum, rising, minimum),
        1 => (falling, maximum, minimum),
        2 => (minimum, maximum, rising),
        3 => (minimum, falling, maximum),
        4 => (rising, minimum, maximum),
        _ => (maximum, minimum, falling),
    };
    [channel(red), channel(green), channel(blue)]
}

fn channel(value: u32) -> u8 {
    u8::try_from(value.min(CHANNEL_MAX)).unwrap_or(0)
}

fn cover_scanlines(seed: u32) -> Vec<u8> {
    let size = usize::try_from(COVER_SIZE).unwrap_or(0);
    let level_count = usize::try_from(PALETTE_LEVELS).unwrap_or(1);
    let mut row_patterns = vec![vec![0_u8; size]; level_count];
    for (level, row) in row_patterns.iter_mut().enumerate() {
        let level_value = u32::try_from(level).unwrap_or(0);
        for (x, pixel) in row.iter_mut().enumerate() {
            let x_value = u32::try_from(x).unwrap_or(0);
            let hue_step = (x_value / PIXEL_BAND_WIDTH + seed) % PALETTE_HUES;
            let color = hue_step * PALETTE_LEVELS + level_value;
            *pixel = u8::try_from(color).unwrap_or(0);
        }
    }
    let mut scanlines = Vec::with_capacity((size + 1) * size);
    for y in 0..COVER_SIZE {
        let level = ((y / LEVEL_BAND_HEIGHT) + seed) % PALETTE_LEVELS;
        let pattern = usize::try_from(level).unwrap_or(0);
        scanlines.push(PNG_FILTER_NONE);
        scanlines.extend_from_slice(&row_patterns[pattern]);
    }
    scanlines
}

fn encode_indexed_png(width: u32, height: u32, palette: &[u8], scanlines: &[u8]) -> Vec<u8> {
    let stream = zlib_stored(scanlines);
    let capacity = PNG_SIGNATURE.len()
        + PNG_CHUNK_HEADER_BYTES
        + PNG_CHUNK_CRC_BYTES
        + PNG_IHDR_LEN
        + PNG_CHUNK_HEADER_BYTES
        + PNG_CHUNK_CRC_BYTES
        + palette.len()
        + PNG_CHUNK_HEADER_BYTES
        + PNG_CHUNK_CRC_BYTES
        + stream.len()
        + PNG_CHUNK_HEADER_BYTES
        + PNG_CHUNK_CRC_BYTES;
    let mut png = Vec::with_capacity(capacity);
    png.extend_from_slice(PNG_SIGNATURE);
    let mut header = [0_u8; PNG_IHDR_LEN];
    header[PNG_IHDR_WIDTH_OFFSET..PNG_IHDR_WIDTH_OFFSET + PNG_DIMENSION_BYTES]
        .copy_from_slice(&width.to_be_bytes());
    header[PNG_IHDR_HEIGHT_OFFSET..PNG_IHDR_HEIGHT_OFFSET + PNG_DIMENSION_BYTES]
        .copy_from_slice(&height.to_be_bytes());
    header[PNG_IHDR_BIT_DEPTH_OFFSET] = PNG_BIT_DEPTH_EIGHT;
    header[PNG_IHDR_COLOR_TYPE_OFFSET] = PNG_COLOR_TYPE_INDEXED;
    header[PNG_IHDR_COMPRESSION_OFFSET] = PNG_COMPRESSION_DEFLATE;
    header[PNG_IHDR_FILTER_OFFSET] = PNG_FILTER_METHOD_DEFAULT;
    header[PNG_IHDR_INTERLACE_OFFSET] = PNG_INTERLACE_NONE;
    write_chunk(&mut png, *b"IHDR", &header);
    write_chunk(&mut png, *b"PLTE", palette);
    write_chunk(&mut png, *b"IDAT", &stream);
    write_chunk(&mut png, *b"IEND", &[]);
    png
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let block_count = raw.len().div_ceil(STORED_BLOCK_LIMIT);
    let capacity = ZLIB_HEADER.len()
        + raw.len()
        + block_count * STORED_BLOCK_HEADER_BYTES
        + ZLIB_TRAILER_BYTES;
    let mut stream = Vec::with_capacity(capacity);
    stream.extend_from_slice(&ZLIB_HEADER);
    let mut offset = 0;
    while offset < raw.len() {
        let remaining = raw.len() - offset;
        let chunk_len = remaining.min(STORED_BLOCK_LIMIT);
        let is_final = offset + chunk_len == raw.len();
        stream.push(u8::from(is_final));
        let length = u16::try_from(chunk_len).unwrap_or(0);
        stream.extend_from_slice(&length.to_le_bytes());
        stream.extend_from_slice(&(!length).to_le_bytes());
        stream.extend_from_slice(&raw[offset..offset + chunk_len]);
        offset += chunk_len;
    }
    stream.extend_from_slice(&adler32(raw).to_be_bytes());
    stream
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut low = 1_u32;
    let mut high = 0_u32;
    for chunk in bytes.chunks(ADLER_CHUNK) {
        for &byte in chunk {
            low += u32::from(byte);
            high += low;
        }
        low %= ADLER_BASE;
        high %= ADLER_BASE;
    }
    (high << 16) | low
}

fn write_chunk(out: &mut Vec<u8>, kind: [u8; 4], body: &[u8]) {
    let length = u32::try_from(body.len()).unwrap_or(0);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc32_parts(&[&kind[..], body]).to_be_bytes());
}

fn crc32_parts(parts: &[&[u8]]) -> u32 {
    let table = crc_table();
    let mut crc = CRC_INITIAL;
    for part in parts {
        for &byte in *part {
            let index = usize::from(crc.to_le_bytes()[0] ^ byte);
            crc = table[index] ^ (crc >> 8);
        }
    }
    !crc
}

fn crc_table() -> &'static [u32; CRC_TABLE_SIZE] {
    static TABLE: OnceLock<[u32; CRC_TABLE_SIZE]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0_u32; CRC_TABLE_SIZE];
        for (index, slot) in table.iter_mut().enumerate() {
            let mut value = u32::try_from(index).unwrap_or(0);
            for _ in 0..8 {
                if value & 1 == 0 {
                    value >>= 1;
                } else {
                    value = (value >> 1) ^ CRC_POLYNOMIAL;
                }
            }
            *slot = value;
        }
        table
    })
}
