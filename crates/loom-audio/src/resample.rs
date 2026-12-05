mod error;

pub use error::ResampleError;
use rubato::{
    Fft, FixedSync, Indexing, Resampler as _, audioadapter_buffers::direct::InterleavedSlice,
};

use crate::{ChannelCount, SampleRate};

const CHUNK_FRAMES: usize = 1024;

pub(crate) struct Resampler {
    conversion: Conversion,
}

enum Conversion {
    PassThrough,
    Fft(Box<FftStream>),
}

struct FftStream {
    resampler: Fft<f32>,
    from: SampleRate,
    to: SampleRate,
    channels: usize,
    pending: Vec<f32>,
    scratch: Vec<f32>,
    delay_frames: usize,
    input_frames: u64,
    output_frames: u64,
}

impl Resampler {
    pub(crate) fn new(
        from: SampleRate,
        to: SampleRate,
        channels: ChannelCount,
    ) -> Result<Self, ResampleError> {
        if from == to {
            return Ok(Self {
                conversion: Conversion::PassThrough,
            });
        }
        let channels = usize::from(channels);
        let resampler = Fft::new(
            sample_rate_hz(from),
            sample_rate_hz(to),
            CHUNK_FRAMES,
            channels,
            FixedSync::Input,
        )
        .map_err(|_| ResampleError::Construction)?;
        let scratch = vec![0.0; resampler.output_frames_max() * channels];
        let delay_frames = resampler.output_delay();
        Ok(Self {
            conversion: Conversion::Fft(Box::new(FftStream {
                resampler,
                from,
                to,
                channels,
                pending: Vec::new(),
                scratch,
                delay_frames,
                input_frames: 0,
                output_frames: 0,
            })),
        })
    }

    pub(crate) fn process(
        &mut self,
        input: &[f32],
        output: &mut Vec<f32>,
    ) -> Result<(), ResampleError> {
        match &mut self.conversion {
            Conversion::PassThrough => {
                output.extend_from_slice(input);
                Ok(())
            }
            Conversion::Fft(stream) => stream.process(input, output),
        }
    }

    pub(crate) fn finish(&mut self, output: &mut Vec<f32>) -> Result<(), ResampleError> {
        match &mut self.conversion {
            Conversion::PassThrough => Ok(()),
            Conversion::Fft(stream) => stream.finish(output),
        }
    }
}

impl FftStream {
    fn process(&mut self, input: &[f32], output: &mut Vec<f32>) -> Result<(), ResampleError> {
        self.pending.extend_from_slice(input);
        self.input_frames += frames_u64(input.len() / self.channels);
        let mut offset = 0;
        while self.pending_frames() - offset >= self.resampler.input_frames_next() {
            let consumed = self.convert_chunk(offset, None, output, u64::MAX)?;
            offset += consumed;
        }
        self.pending.drain(..offset * self.channels);
        Ok(())
    }

    fn finish(&mut self, output: &mut Vec<f32>) -> Result<(), ResampleError> {
        let expected = self.expected_output_frames();
        let remaining = self.pending_frames();
        if remaining > 0 {
            self.convert_chunk(0, Some(remaining), output, expected)?;
            self.pending.clear();
        }
        while self.output_frames < expected {
            self.convert_chunk(0, Some(0), output, expected)?;
        }
        Ok(())
    }

    fn convert_chunk(
        &mut self,
        offset: usize,
        partial: Option<usize>,
        output: &mut Vec<f32>,
        limit: u64,
    ) -> Result<usize, ResampleError> {
        let input = InterleavedSlice::new(&self.pending, self.channels, self.pending_frames())
            .map_err(|_| ResampleError::Buffer)?;
        let scratch_frames = self.scratch.len() / self.channels;
        let mut scratch =
            InterleavedSlice::new_mut(&mut self.scratch, self.channels, scratch_frames)
                .map_err(|_| ResampleError::Buffer)?;
        let mut indexing = Indexing::new().input_offset(offset);
        if let Some(length) = partial {
            indexing = indexing.partial_len(length);
        }
        let (consumed, produced) = self
            .resampler
            .process_into_buffer(&input, &mut scratch, Some(&indexing))
            .map_err(|_| ResampleError::Conversion)?;
        let trimmed = produced.min(self.delay_frames);
        self.delay_frames -= trimmed;
        let allowed = limit.saturating_sub(self.output_frames);
        let emitted = usize::try_from(allowed).map_or(produced - trimmed, |allowed| {
            (produced - trimmed).min(allowed)
        });
        let start = trimmed * self.channels;
        let end = start + emitted * self.channels;
        output.extend_from_slice(self.scratch.get(start..end).ok_or(ResampleError::Buffer)?);
        self.output_frames += frames_u64(emitted);
        Ok(consumed)
    }

    fn pending_frames(&self) -> usize {
        self.pending.len() / self.channels
    }

    fn expected_output_frames(&self) -> u64 {
        let from = u64::from(self.from.0.get());
        let to = u64::from(self.to.0.get());
        (self.input_frames * to).div_ceil(from)
    }
}

fn sample_rate_hz(rate: SampleRate) -> usize {
    usize::try_from(rate.0.get()).unwrap_or(usize::MAX)
}

fn frames_u64(frames: usize) -> u64 {
    u64::try_from(frames).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::num::{NonZeroU16, NonZeroU32};

    use super::{ResampleError, Resampler};
    use crate::{ChannelCount, SampleRate};

    const CD_HZ: u32 = 44_100;
    const DEVICE_HZ: u32 = 48_000;
    const CD_RATE: SampleRate = SampleRate(NonZeroU32::new(CD_HZ).unwrap());
    const DEVICE_RATE: SampleRate = SampleRate(NonZeroU32::new(DEVICE_HZ).unwrap());
    const STEREO: ChannelCount = ChannelCount(NonZeroU16::new(2).unwrap());
    const BLOCK_FRAMES: usize = 4_096;
    const BLOCK_COUNT: usize = 7;
    const ODD_TAIL_FRAMES: usize = 333;
    const RAMP_PERIOD: u16 = 1_000;
    const LEVEL: f32 = 0.5;
    const LEVEL_TOLERANCE: f32 = 0.01;

    fn ramp(frames: usize) -> Vec<f32> {
        (0..frames * usize::from(STEREO))
            .zip((0..RAMP_PERIOD).cycle())
            .map(|(_, step)| f32::from(step) / f32::from(RAMP_PERIOD))
            .collect()
    }

    fn render(resampler: &mut Resampler, blocks: &[Vec<f32>]) -> Result<Vec<f32>, ResampleError> {
        let mut output = Vec::new();
        for block in blocks {
            resampler.process(block, &mut output)?;
        }
        resampler.finish(&mut output)?;
        Ok(output)
    }

    fn device_frames(cd_frames: usize) -> usize {
        (cd_frames * usize::try_from(DEVICE_HZ).unwrap_or_default())
            .div_ceil(usize::try_from(CD_HZ).unwrap_or(1))
    }

    #[test]
    fn passes_samples_through_unchanged_when_the_rates_match() -> Result<(), ResampleError> {
        let mut resampler = Resampler::new(CD_RATE, CD_RATE, STEREO)?;
        let blocks = vec![ramp(BLOCK_FRAMES); BLOCK_COUNT];

        let output = render(&mut resampler, &blocks)?;

        assert_eq!(output, blocks.concat());
        Ok(())
    }

    #[test]
    fn keeps_the_final_partial_chunk_when_converting_rates() -> Result<(), ResampleError> {
        let mut resampler = Resampler::new(CD_RATE, DEVICE_RATE, STEREO)?;
        let blocks = vec![ramp(BLOCK_FRAMES), ramp(ODD_TAIL_FRAMES)];

        let output = render(&mut resampler, &blocks)?;

        let expected_frames = device_frames(BLOCK_FRAMES + ODD_TAIL_FRAMES);
        assert_eq!(output.len(), expected_frames * usize::from(STEREO));
        Ok(())
    }

    #[test]
    fn trims_the_resampler_delay_so_a_constant_signal_keeps_its_level() -> Result<(), ResampleError>
    {
        let mut resampler = Resampler::new(CD_RATE, DEVICE_RATE, STEREO)?;
        let constant = vec![LEVEL; (BLOCK_FRAMES + ODD_TAIL_FRAMES) * usize::from(STEREO)];

        let output = render(&mut resampler, &[constant])?;

        let count = f32::from(u16::try_from(output.len()).unwrap_or(u16::MAX));
        let mean = output.iter().sum::<f32>() / count;
        assert!((mean - LEVEL).abs() <= LEVEL_TOLERANCE, "mean level {mean}");
        Ok(())
    }
}
