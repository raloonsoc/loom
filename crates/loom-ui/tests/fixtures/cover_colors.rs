const CHANNEL_MAX: f32 = 255.0;
const EXACT: f32 = 0.0001;
const ALPHA_ROUND_TRIP: f32 = 1.01;
const LOSSY_DECODER: f32 = 0.25;
const RGB: &[[f32; 3]] = &[
    [216.0, 43.0, 52.0],
    [50.0, 84.0, 220.0],
    [55.0, 206.0, 93.0],
];
const JPEG_RGB: &[[f32; 3]] = &[
    [217.0, 43.0, 52.0],
    [50.0, 84.0, 220.0],
    [55.0, 206.0, 93.0],
];

pub struct Fixture {
    pub name: &'static str,
    pub bytes: &'static [u8],
    pub size: [u32; 2],
    rgb: &'static [[f32; 3]],
    tolerance: f32,
}

impl Fixture {
    pub fn check(&self, channels: &[[f32; 3]]) {
        assert_eq!(channels.len(), self.rgb.len(), "{} color count", self.name);
        for (index, (actual, expected)) in channels.iter().zip(self.rgb).enumerate() {
            let actual = actual.map(|channel| channel * CHANNEL_MAX);
            let error = actual
                .iter()
                .zip(expected)
                .map(|(actual, expected)| (actual - expected).abs())
                .fold(0.0, f32::max);
            assert!(
                error <= self.tolerance,
                "{} color {index}: {actual:?} differs from {expected:?} by {error}",
                self.name
            );
        }
    }
}

macro_rules! cover {
    ($file:literal, $size:expr, $rgb:expr, $tolerance:expr) => {
        Fixture {
            name: $file,
            bytes: include_bytes!(concat!("cover_colors/", $file)),
            size: $size,
            rgb: $rgb,
            tolerance: $tolerance,
        }
    };
}

pub const COVERS: &[Fixture] = &[
    cover!("cover.jpg", [96, 16], JPEG_RGB, EXACT),
    cover!("oriented.jpg", [16, 96], JPEG_RGB, EXACT),
    cover!(
        "textured.jpg",
        [96, 16],
        &[
            [209.9544, 37.954_41, 49.954_41],
            [50.685_42, 85.685_42, 227.685_42],
            [52.937_98, 205.937_99, 88.937_98]
        ],
        LOSSY_DECODER
    ),
    cover!("alpha.png", [16, 12], RGB, ALPHA_ROUND_TRIP),
    cover!("display-p3.png", [16, 8], RGB, ALPHA_ROUND_TRIP),
    cover!("display-p3-icc.png", [16, 8], RGB, ALPHA_ROUND_TRIP),
    cover!(
        "grayscale.png",
        [8, 8],
        &[[43.0, 43.0, 43.0], [183.0, 183.0, 183.0]],
        EXACT
    ),
    cover!(
        "grayscale16.png",
        [8, 1],
        &[[44.0, 44.0, 44.0], [182.0, 182.0, 182.0]],
        EXACT
    ),
    cover!("cover.gif", [96, 16], RGB, EXACT),
    cover!("cover.webp", [96, 16], RGB, EXACT),
    cover!(
        "lossy.webp",
        [96, 16],
        &[
            [216.957_44, 41.957_45, 50.957_45],
            [50.042_73, 84.961_54, 220.991_47],
            [55.0, 205.4, 93.408_34]
        ],
        LOSSY_DECODER
    ),
    cover!("animated.webp", [96, 16], RGB, EXACT),
];
