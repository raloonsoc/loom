use std::io;

use symphonia::core::errors::Error as SymphoniaError;
use thiserror::Error;

use crate::StreamError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DecodeError {
    #[error("audio stream failed: {0}")]
    Stream(StreamError),
    #[error("reading the audio source failed: {0:?}")]
    Io(io::ErrorKind),
    #[error("malformed audio data: {0}")]
    Malformed(&'static str),
    #[error("unsupported audio format or codec: {0}")]
    Unsupported(&'static str),
    #[error("audio decoding limit reached: {0}")]
    LimitExceeded(&'static str),
    #[error("audio source cannot be seeked")]
    Unseekable,
    #[error("audio stream changed and needs a decoder reset")]
    StreamChanged,
    #[error("audio source has no audio track")]
    NoAudioTrack,
    #[error("audio track does not declare its sample rate")]
    MissingSampleRate,
    #[error("audio track does not declare its channels")]
    MissingChannels,
    #[error("decoded audio does not match the track format")]
    FormatChanged,
    #[error("audio decoding failed")]
    Failed,
}

impl From<SymphoniaError> for DecodeError {
    fn from(error: SymphoniaError) -> Self {
        match error {
            SymphoniaError::IoError(error) => Self::from(error),
            SymphoniaError::DecodeError(reason) => Self::Malformed(reason),
            SymphoniaError::Unsupported(feature) => Self::Unsupported(feature),
            SymphoniaError::LimitError(constraint) => Self::LimitExceeded(constraint),
            SymphoniaError::SeekError(_) => Self::Unseekable,
            SymphoniaError::ResetRequired => Self::StreamChanged,
            _ => Self::Failed,
        }
    }
}

impl From<io::Error> for DecodeError {
    fn from(error: io::Error) -> Self {
        error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<StreamError>())
            .map_or_else(|| Self::Io(error.kind()), |stream| Self::Stream(*stream))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::DecodeError;
    use crate::StreamError;

    #[test]
    fn keeps_the_stream_error_carried_by_an_io_error() {
        let error = io::Error::from(StreamError::Timeout);

        assert_eq!(
            DecodeError::from(error),
            DecodeError::Stream(StreamError::Timeout)
        );
    }

    #[test]
    fn keeps_the_kind_of_a_plain_io_error() {
        let error = io::Error::from(io::ErrorKind::PermissionDenied);

        assert_eq!(
            DecodeError::from(error),
            DecodeError::Io(io::ErrorKind::PermissionDenied)
        );
    }
}
