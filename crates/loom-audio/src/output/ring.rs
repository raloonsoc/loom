use std::{thread, time::Duration};

use cpal::{FromSample, Sample};
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Observer, Producer, Split},
};

use crate::AudioFormat;

const FULL_RING_POLL_INTERVAL: Duration = Duration::from_millis(5);
const MILLIS_PER_SECOND: u128 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    Delivered,
    ConsumerGone,
}

pub(crate) struct SampleProducer {
    inner: HeapProd<f32>,
}

pub struct SampleConsumer {
    inner: HeapCons<f32>,
    channels: usize,
}

pub(crate) fn sample_ring(
    format: AudioFormat,
    duration: Duration,
) -> (SampleProducer, SampleConsumer) {
    let channels = usize::from(format.channels);
    let frames = u128::from(format.sample_rate.0.get()) * duration.as_millis() / MILLIS_PER_SECOND;
    let frames = usize::try_from(frames).unwrap_or(usize::MAX).max(1);
    let (producer, consumer) = HeapRb::new(frames.saturating_mul(channels)).split();
    (
        SampleProducer { inner: producer },
        SampleConsumer {
            inner: consumer,
            channels,
        },
    )
}

impl SampleProducer {
    pub(crate) fn push_all(&mut self, mut samples: &[f32]) -> Delivery {
        loop {
            let pushed = self.inner.push_slice(samples);
            samples = samples.get(pushed..).unwrap_or_default();
            if samples.is_empty() {
                return Delivery::Delivered;
            }
            if !self.inner.read_is_held() {
                return Delivery::ConsumerGone;
            }
            thread::sleep(FULL_RING_POLL_INTERVAL);
        }
    }
}

impl SampleConsumer {
    pub fn fill<T: Sample + FromSample<f32>>(&mut self, output: &mut [T]) -> usize {
        let available = self.inner.occupied_len().min(output.len());
        let whole_samples = available - available % self.channels;
        for slot in output.iter_mut().take(whole_samples) {
            *slot = self.inner.try_pop().map_or(T::EQUILIBRIUM, T::from_sample);
        }
        for slot in output.iter_mut().skip(whole_samples) {
            *slot = T::EQUILIBRIUM;
        }
        whole_samples
    }

    #[must_use]
    pub fn is_exhausted(&self) -> bool {
        !self.inner.write_is_held() && self.inner.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        num::{NonZeroU16, NonZeroU32},
        time::Duration,
    };

    use super::{Delivery, sample_ring};
    use crate::{AudioFormat, ChannelCount, SampleRate};

    const FORMAT: AudioFormat = AudioFormat {
        sample_rate: SampleRate(NonZeroU32::new(1_000).unwrap()),
        channels: ChannelCount(NonZeroU16::new(2).unwrap()),
    };
    const TEN_FRAMES: Duration = Duration::from_millis(10);

    #[test]
    fn copies_buffered_samples_and_pads_the_underrun_with_silence() {
        let (mut producer, mut consumer) = sample_ring(FORMAT, TEN_FRAMES);
        assert_eq!(
            producer.push_all(&[0.5, -0.5, 0.25, -0.25]),
            Delivery::Delivered
        );
        let mut output = [1.0_f32; 8];

        let written = consumer.fill(&mut output);

        assert_eq!(written, 4);
        assert_eq!(output, [0.5, -0.5, 0.25, -0.25, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn writes_only_silence_when_the_ring_is_empty() {
        let (_producer, mut consumer) = sample_ring(FORMAT, TEN_FRAMES);
        let mut output = [i16::MAX; 4];

        assert_eq!(consumer.fill(&mut output), 0);
        assert_eq!(output, [0; 4]);
    }

    #[test]
    fn leaves_a_partial_frame_in_the_ring_so_channels_stay_aligned() {
        let (mut producer, mut consumer) = sample_ring(FORMAT, TEN_FRAMES);
        assert_eq!(producer.push_all(&[0.5, -0.5, 0.25]), Delivery::Delivered);
        let mut output = [1.0_f32; 4];

        assert_eq!(consumer.fill(&mut output), 2);
        assert_eq!(output, [0.5, -0.5, 0.0, 0.0]);
        assert_eq!(producer.push_all(&[-0.25]), Delivery::Delivered);
        assert_eq!(consumer.fill(&mut output), 2);
        assert_eq!(output, [0.25, -0.25, 0.0, 0.0]);
    }

    #[test]
    fn converts_samples_to_the_device_sample_format() {
        let (mut producer, mut consumer) = sample_ring(FORMAT, TEN_FRAMES);
        assert_eq!(producer.push_all(&[1.0, 0.0]), Delivery::Delivered);
        let mut output = [0_i16; 2];

        consumer.fill(&mut output);

        assert_eq!(output, [i16::MAX, 0]);
    }

    #[test]
    fn stops_pushing_once_the_consumer_is_dropped() {
        let (mut producer, consumer) = sample_ring(FORMAT, TEN_FRAMES);
        drop(consumer);

        assert_eq!(producer.push_all(&[0.0; 64]), Delivery::ConsumerGone);
    }

    #[test]
    fn is_exhausted_once_the_producer_is_dropped_and_the_ring_drained() {
        let (mut producer, mut consumer) = sample_ring(FORMAT, TEN_FRAMES);
        assert_eq!(producer.push_all(&[0.5, -0.5]), Delivery::Delivered);
        drop(producer);
        assert!(!consumer.is_exhausted());

        consumer.fill(&mut [0.0_f32; 2]);

        assert!(consumer.is_exhausted());
    }
}
