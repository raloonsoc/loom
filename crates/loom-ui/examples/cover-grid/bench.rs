use std::io::Write as _;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use rune::{ImageCache, Tx};

use crate::SCROLL_KEY;

const PERCENT_DENOMINATOR: usize = 100;
const PERCENT_MEDIAN: usize = 50;
const PERCENT_P95: usize = 95;
const PERCENT_P99: usize = 99;
const SPIKE_FACTOR: f64 = 1.5;
const MILLIS_PER_SECOND: f64 = 1_000.0;
const WARMUP_SECONDS: f64 = 1.0;
const HALF_FRACTION: f64 = 0.5;
const ROUND_TRIP_FACTOR: f64 = 2.0;
const MIN_PRESENTED_FRAMES: usize = 2;

pub(crate) struct FrameSample {
    pub(crate) presented_at: Option<Instant>,
    pub(crate) reported_at: Instant,
}

pub(crate) struct Bench {
    seconds: Option<f64>,
    points_per_second: Option<f64>,
    frames: Receiver<FrameSample>,
    warmup_started: Option<Instant>,
    started: Option<Instant>,
    start_resident_bytes: u64,
    half_resident_bytes: Option<u64>,
    finished: bool,
}

impl Bench {
    pub(crate) fn new(
        seconds: Option<f64>,
        points_per_second: Option<f64>,
        frames: Receiver<FrameSample>,
    ) -> Self {
        Self {
            seconds,
            points_per_second,
            frames,
            warmup_started: None,
            started: None,
            start_resident_bytes: 0,
            half_resident_bytes: None,
            finished: false,
        }
    }

    pub(crate) fn poll(&mut self, scroll_max: f32, tx: &mut Tx) {
        let Some(seconds) = self.seconds.filter(|_| !self.finished) else {
            return;
        };
        tx.wake_after(Duration::ZERO);
        let warmup_started = self.warmup_started.get_or_insert_with(Instant::now);
        if self.started.is_none() {
            if warmup_started.elapsed().as_secs_f64() < WARMUP_SECONDS {
                return;
            }
            if scroll_max <= 0.0 {
                self.finished = true;
                tracing::error!("cover-grid benchmark cannot scroll after the warm-up; quitting");
                tx.quit();
                return;
            }
            self.start();
        }
        let Some(started) = self.started else {
            return;
        };
        let elapsed = started.elapsed().as_secs_f64();
        if elapsed >= seconds {
            self.finished = true;
            self.report(started);
            tx.quit();
            return;
        }
        if elapsed >= seconds * HALF_FRACTION && self.half_resident_bytes.is_none() {
            self.half_resident_bytes = Some(ImageCache::gpu_stats().resident_bytes);
        }
        let offset = offset_at(
            elapsed,
            seconds,
            f64::from(scroll_max),
            self.points_per_second,
        );
        tx.scroll_to_instant_f64(SCROLL_KEY, 0.0, offset);
    }

    fn start(&mut self) {
        self.started = Some(Instant::now());
        self.start_resident_bytes = ImageCache::gpu_stats().resident_bytes;
    }

    fn report(&self, started: Instant) {
        let mut frames = Vec::new();
        let mut discarded = 0_usize;
        for sample in self.frames.try_iter() {
            if sample.reported_at < started {
                continue;
            }
            match sample.presented_at {
                Some(presented) if presented >= started => frames.push(presented),
                Some(_) => {}
                None => discarded += 1,
            }
        }
        if frames.len() < MIN_PRESENTED_FRAMES {
            tracing::error!(
                frames = frames.len(),
                discarded,
                "cover-grid benchmark recorded fewer than {MIN_PRESENTED_FRAMES} presented frames"
            );
            return;
        }
        let mut sorted: Vec<f64> = frames
            .windows(2)
            .map(|pair| pair[1].duration_since(pair[0]).as_secs_f64() * MILLIS_PER_SECOND)
            .collect();
        sorted.sort_unstable_by(f64::total_cmp);
        let median = percentile(&sorted, PERCENT_MEDIAN);
        let p95 = percentile(&sorted, PERCENT_P95);
        let p99 = percentile(&sorted, PERCENT_P99);
        let max = sorted.last().copied().unwrap_or(0.0);
        let cutoff = median * SPIKE_FACTOR;
        let over_cutoff = sorted.iter().filter(|&&interval| interval > cutoff).count();
        let line = format!(
            "frames={} discarded={} p50_ms={:.2} p95_ms={:.2} p99_ms={:.2} max_ms={:.2} over_1_5x_median={} gpu_resident_bytes_start={} gpu_resident_bytes_half={} gpu_resident_bytes_end={}\n",
            frames.len(),
            discarded,
            median,
            p95,
            p99,
            max,
            over_cutoff,
            self.start_resident_bytes,
            self.half_resident_bytes.unwrap_or_default(),
            ImageCache::gpu_stats().resident_bytes,
        );
        if let Err(error) = std::io::stdout().lock().write_all(line.as_bytes()) {
            tracing::error!(%error, "could not write the benchmark result");
        }
    }
}

pub(crate) fn offset_at(elapsed: f64, seconds: f64, scroll_max: f64, speed: Option<f64>) -> f64 {
    let round_trip = ROUND_TRIP_FACTOR * scroll_max;
    if round_trip <= 0.0 || seconds <= 0.0 || !elapsed.is_finite() || elapsed < 0.0 {
        return 0.0;
    }
    let travelled = match speed {
        Some(points_per_second) => elapsed * points_per_second,
        None => elapsed / seconds * round_trip,
    };
    let position = travelled % round_trip;
    position.min(round_trip - position)
}

pub(crate) fn percentile(sorted: &[f64], percent: usize) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let last = sorted.len() - 1;
    let rank = (sorted.len() * percent)
        .div_ceil(PERCENT_DENOMINATOR)
        .saturating_sub(1)
        .min(last);
    sorted[rank]
}
