use thiserror::Error;

use crate::{AudioFormat, DecodeError, Decoder, ResampleError, remix::Remix, resample::Resampler};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PipelineError {
    #[error(transparent)]
    Decode(#[from] DecodeError),
    #[error(transparent)]
    Resample(#[from] ResampleError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Decoding,
    Finished,
}

pub struct Pipeline {
    decoder: Decoder,
    resampler: Resampler,
    remix: Remix,
    resampled: Vec<f32>,
    remixed: Vec<f32>,
    progress: Progress,
}

impl Pipeline {
    /// # Errors
    ///
    /// Returns [`PipelineError`] when no resampler can convert the decoder
    /// sample rate into the output sample rate.
    pub fn new(decoder: Decoder, output: AudioFormat) -> Result<Self, PipelineError> {
        let source = decoder.format();
        let resampler = Resampler::new(source.sample_rate, output.sample_rate, source.channels)?;
        let remix = Remix::new(
            decoder.layout(),
            usize::from(source.channels),
            usize::from(output.channels),
        );
        Ok(Self {
            decoder,
            resampler,
            remix,
            resampled: Vec::new(),
            remixed: Vec::new(),
            progress: Progress::Decoding,
        })
    }

    /// # Errors
    ///
    /// Returns [`PipelineError`] when decoding or resampling fails.
    pub fn next_block(&mut self) -> Result<Option<&[f32]>, PipelineError> {
        while self.progress == Progress::Decoding {
            self.resampled.clear();
            if let Some(block) = self.decoder.next_block()? {
                self.resampler.process(block, &mut self.resampled)?;
            } else {
                self.resampler.finish(&mut self.resampled)?;
                self.progress = Progress::Finished;
            }
            if !self.resampled.is_empty() {
                self.remixed.clear();
                self.remix.apply(&self.resampled, &mut self.remixed);
                return Ok(Some(&self.remixed));
            }
        }
        Ok(None)
    }
}
