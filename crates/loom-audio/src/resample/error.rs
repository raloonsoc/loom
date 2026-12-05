use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ResampleError {
    #[error("failed to create the resampler")]
    Construction,
    #[error("resampler buffers do not match the channel layout")]
    Buffer,
    #[error("failed to resample audio")]
    Conversion,
}
