use std::{sync::Arc, thread, time::Duration};

use cpal::{FromSample, Sample};
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Observer, Producer, Split},
};

use super::{Gate, Transport};
use crate::AudioFormat;

const PLAYING_RING_CHECK: Duration = Duration::from_millis(20);
const HELD_RING_CHECK: Duration = Duration::from_secs(1);
const MILLIS_PER_SECOND: u128 = 1_000;
const FULL_SCALE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    Delivered,
    ConsumerGone,
}

pub(crate) struct SampleProducer {
    inner: HeapProd<f32>,
    transport: Arc<Transport>,
}

pub struct SampleConsumer {
    inner: HeapCons<f32>,
    channels: usize,
    transport: Arc<Transport>,
}

pub(crate) fn sample_ring(
    format: AudioFormat,
    duration: Duration,
) -> (SampleProducer, SampleConsumer, Arc<Transport>) {
    let channels = usize::from(format.channels);
    let frames = u128::from(format.sample_rate.0.get()) * duration.as_millis() / MILLIS_PER_SECOND;
    let frames = usize::try_from(frames).unwrap_or(usize::MAX).max(1);
    let (producer, consumer) = HeapRb::new(frames.saturating_mul(channels)).split();
    let transport = Arc::new(Transport::default());
    (
        SampleProducer {
            inner: producer,
            transport: Arc::clone(&transport),
        },
        SampleConsumer {
            inner: consumer,
            channels,
            transport: Arc::clone(&transport),
        },
        transport,
    )
}

impl SampleProducer {
    pub(crate) fn push_all(&mut self, mut samples: &[f32]) -> Delivery {
        loop {
            let pushed = self.inner.push_slice(samples);
            if pushed > 0 {
                self.transport.record_pushed(pushed);
            }
            samples = samples.get(pushed..).unwrap_or_default();
            if samples.is_empty() {
                return Delivery::Delivered;
            }
            if !self.inner.read_is_held() {
                return Delivery::ConsumerGone;
            }
            self.wait_for_room();
        }
    }

    fn wait_for_room(&self) {
        self.transport.set_waiting_producer();
        match self.transport.gate() {
            Gate::Open => thread::sleep(PLAYING_RING_CHECK),
            Gate::Closed => thread::park_timeout(HELD_RING_CHECK),
        }
    }

    pub(crate) fn is_abandoned(&self) -> bool {
        !self.inner.read_is_held()
    }
}

impl Drop for SampleProducer {
    fn drop(&mut self) {
        self.transport.mark_producer_finished();
    }
}

impl SampleConsumer {
    pub fn fill<T: Sample + FromSample<f32>>(&mut self, output: &mut [T]) -> usize {
        let gate = self.transport.gate();
        let written = match gate {
            Gate::Open => self.pop_into(output),
            Gate::Closed => 0,
        };
        for slot in output.iter_mut().skip(written) {
            *slot = T::EQUILIBRIUM;
        }
        let producer_alive = self.inner.write_is_held();
        match gate {
            Gate::Open if written == 0 && !output.is_empty() && producer_alive => {
                self.transport.set_starved(true);
            }
            Gate::Open if written > 0 || !producer_alive => {
                self.transport.set_starved(false);
            }
            Gate::Open => {}
            Gate::Closed => {
                self.transport.set_starved(false);
            }
        }
        if self.is_exhausted() {
            self.transport.mark_drained();
        }
        written
    }

    #[must_use]
    pub fn is_exhausted(&self) -> bool {
        !self.inner.write_is_held() && self.inner.is_empty()
    }

    fn pop_into<T: Sample + FromSample<f32>>(&mut self, output: &mut [T]) -> usize {
        let available = self.inner.occupied_len().min(output.len());
        let whole_samples = available - available % self.channels;
        let gain = self.transport.gain();
        for slot in output.iter_mut().take(whole_samples) {
            *slot = self.inner.try_pop().map_or(T::EQUILIBRIUM, |sample| {
                T::from_sample((sample * gain).clamp(-FULL_SCALE, FULL_SCALE))
            });
        }
        if whole_samples > 0 {
            self.transport.record_popped(whole_samples);
        }
        let frames = whole_samples / self.channels;
        self.transport
            .record_played(u64::try_from(frames).unwrap_or(u64::MAX));
        whole_samples
    }
}

#[cfg(test)]
mod tests {
    use std::{
        num::{NonZeroU16, NonZeroU32},
        sync::Arc,
        thread,
        time::{Duration, Instant},
    };

    use loom_domain::Volume;

    use super::{Delivery, HELD_RING_CHECK, SampleConsumer, SampleProducer, sample_ring};
    use crate::{
        AudioFormat, ChannelCount, SampleRate,
        output::{Gate, Transport},
    };

    const FORMAT: AudioFormat = AudioFormat {
        sample_rate: SampleRate(NonZeroU32::new(1_000).unwrap()),
        channels: ChannelCount(NonZeroU16::new(2).unwrap()),
    };
    const TEN_FRAMES: Duration = Duration::from_millis(10);

    fn open_ring() -> (SampleProducer, SampleConsumer, Arc<Transport>) {
        let (producer, consumer, transport) = sample_ring(FORMAT, TEN_FRAMES);
        transport.set_gate(Gate::Open);
        (producer, consumer, transport)
    }

    #[test]
    fn copies_buffered_samples_and_pads_the_underrun_with_silence() {
        let (mut producer, mut consumer, _) = open_ring();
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
        let (_producer, mut consumer, _) = open_ring();
        let mut output = [i16::MAX; 4];

        assert_eq!(consumer.fill(&mut output), 0);
        assert_eq!(output, [0; 4]);
    }

    #[test]
    fn leaves_a_partial_frame_in_the_ring_so_channels_stay_aligned() {
        let (mut producer, mut consumer, _) = open_ring();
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
        let (mut producer, mut consumer, _) = open_ring();
        assert_eq!(producer.push_all(&[1.0, 0.0]), Delivery::Delivered);
        let mut output = [0_i16; 2];

        consumer.fill(&mut output);

        assert_eq!(output, [i16::MAX, 0]);
    }

    #[test]
    fn stops_pushing_once_the_consumer_is_dropped() {
        let (mut producer, consumer, _) = open_ring();
        drop(consumer);

        assert_eq!(producer.push_all(&[0.0; 64]), Delivery::ConsumerGone);
    }

    #[test]
    fn is_exhausted_once_the_producer_is_dropped_and_the_ring_drained() {
        let (mut producer, mut consumer, _) = open_ring();
        assert_eq!(producer.push_all(&[0.5, -0.5]), Delivery::Delivered);
        drop(producer);
        assert!(!consumer.is_exhausted());

        consumer.fill(&mut [0.0_f32; 2]);

        assert!(consumer.is_exhausted());
    }

    #[test]
    fn plays_nothing_while_the_gate_is_closed() {
        let (mut producer, mut consumer, transport) = sample_ring(FORMAT, TEN_FRAMES);
        assert_eq!(producer.push_all(&[0.5, -0.5]), Delivery::Delivered);
        let mut output = [1.0_f32; 2];

        assert_eq!(consumer.fill(&mut output), 0);
        assert_eq!(output, [0.0, 0.0]);
        assert_eq!(transport.frames_played(), 0);

        transport.set_gate(Gate::Open);

        assert_eq!(consumer.fill(&mut output), 2);
        assert_eq!(output, [0.5, -0.5]);
    }

    #[test]
    fn opening_the_gate_wakes_a_producer_held_by_a_full_ring() {
        let (mut producer, mut consumer, transport) = sample_ring(FORMAT, TEN_FRAMES);
        let held = thread::spawn(move || {
            let delivery = producer.push_all(&[0.5; 40]);
            (delivery, Instant::now())
        });
        while transport.buffered_samples() < 20 {
            thread::yield_now();
        }
        thread::sleep(TEN_FRAMES);
        let opened = Instant::now();

        transport.set_gate(Gate::Open);
        consumer.fill(&mut [0.0_f32; 20]);

        let Ok((delivery, delivered)) = held.join() else {
            unreachable!("the producer thread ends");
        };
        assert_eq!(delivery, Delivery::Delivered);
        assert!(delivered.saturating_duration_since(opened) < HELD_RING_CHECK / 2);
    }

    #[test]
    fn counts_the_frames_played_and_reports_when_the_ring_drained() {
        let (mut producer, mut consumer, transport) = open_ring();
        assert_eq!(
            producer.push_all(&[0.5, -0.5, 0.25, -0.25]),
            Delivery::Delivered
        );
        drop(producer);

        consumer.fill(&mut [0.0_f32; 2]);

        assert_eq!(transport.frames_played(), 1);
        assert!(!transport.is_drained());

        consumer.fill(&mut [0.0_f32; 8]);

        assert_eq!(transport.frames_played(), 2);
        assert!(transport.is_drained());
    }

    #[test]
    fn reports_an_abandoned_producer_once_the_consumer_is_dropped() {
        let (producer, consumer, _) = open_ring();
        assert!(!producer.is_abandoned());

        drop(consumer);

        assert!(producer.is_abandoned());
    }

    #[test]
    fn plays_samples_unchanged_at_full_volume() {
        let (mut producer, mut consumer, _) = open_ring();
        assert_eq!(producer.push_all(&[0.5, -0.5]), Delivery::Delivered);
        let mut output = [0.0_f32; 2];

        consumer.fill(&mut output);

        assert_eq!(output, [0.5, -0.5]);
    }

    #[test]
    fn scales_samples_by_the_volume() {
        let (mut producer, mut consumer, transport) = open_ring();
        let half = Volume::try_from(50);
        assert!(half.is_ok(), "fifty percent is a valid volume");
        transport.set_volume(half.unwrap_or_default());
        assert_eq!(producer.push_all(&[0.5, -0.5]), Delivery::Delivered);
        let mut output = [0.0_f32; 2];

        consumer.fill(&mut output);

        assert_eq!(output, [0.25, -0.25]);
    }

    #[test]
    fn reports_starvation_when_open_ring_runs_empty_while_producer_is_alive() {
        let (mut producer, mut consumer, transport) = open_ring();
        let mut output = [0.0_f32; 4];

        assert_eq!(consumer.fill(&mut output), 0);
        assert!(transport.is_starved());
        assert_eq!(transport.buffered_samples(), 0);

        assert_eq!(producer.push_all(&[0.5, -0.5]), Delivery::Delivered);
        assert_eq!(transport.buffered_samples(), 2);

        assert_eq!(consumer.fill(&mut output), 2);
        assert!(!transport.is_starved());
        assert_eq!(transport.buffered_samples(), 0);
    }

    #[test]
    fn never_reports_starvation_while_gate_is_closed_or_after_eof() {
        let (producer, mut consumer, transport) = sample_ring(FORMAT, TEN_FRAMES);
        let mut output = [0.0_f32; 4];

        assert_eq!(consumer.fill(&mut output), 0);
        assert!(!transport.is_starved());

        drop(producer);
        assert!(transport.is_producer_finished());
        transport.set_gate(Gate::Open);
        assert_eq!(consumer.fill(&mut output), 0);
        assert!(!transport.is_starved());
        assert!(transport.is_drained());
    }
}
