use std::io;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StreamError {
    #[error("HTTP status {0}")]
    HttpStatus(u16),
    #[error("connection failed")]
    Connection,
    #[error("stream timed out")]
    Timeout,
    #[error("TLS failure")]
    Tls,
    #[error("protocol failure")]
    Protocol,
    #[error("request failed")]
    Request,
    #[error("server ignored the byte range request")]
    RangeIgnored,
    #[error("server answered with an unexpected content range")]
    UnexpectedContentRange,
    #[error("failed to start the stream reader thread")]
    ReaderThread,
    #[error("stream reader thread stopped unexpectedly")]
    ReaderStopped,
    #[error("station playlist names no playable stream")]
    EmptyPlaylist,
}

impl From<ureq::Error> for StreamError {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(status) => Self::HttpStatus(status),
            ureq::Error::Timeout(_) => Self::Timeout,
            ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::Io(_)
            | ureq::Error::ConnectProxyFailed(_) => Self::Connection,
            ureq::Error::Tls(_) | ureq::Error::Rustls(_) | ureq::Error::Pem(_) => Self::Tls,
            ureq::Error::Protocol(_) => Self::Protocol,
            _ => Self::Request,
        }
    }
}

impl From<io::Error> for StreamError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::TimedOut {
            return Self::Timeout;
        }
        Self::from(ureq::Error::from(error))
    }
}

impl From<StreamError> for io::Error {
    fn from(error: StreamError) -> Self {
        match error {
            StreamError::Timeout => Self::new(io::ErrorKind::TimedOut, error),
            _ => Self::other(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::StreamError;

    #[test]
    fn maps_status_errors_to_their_code() {
        assert_eq!(
            StreamError::from(ureq::Error::StatusCode(503)),
            StreamError::HttpStatus(503)
        );
    }

    #[test]
    fn maps_transport_io_errors_to_connection_failures() {
        let error = io::Error::from(io::ErrorKind::ConnectionReset);

        assert_eq!(StreamError::from(error), StreamError::Connection);
    }

    #[test]
    fn maps_timed_out_io_errors_to_stream_timeouts() {
        let error = io::Error::from(io::ErrorKind::TimedOut);

        assert_eq!(StreamError::from(error), StreamError::Timeout);
    }

    #[test]
    fn wraps_into_an_io_error_that_keeps_the_stream_error() {
        let error = io::Error::from(StreamError::Timeout);

        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<StreamError>()),
            Some(&StreamError::Timeout)
        );
    }
}
