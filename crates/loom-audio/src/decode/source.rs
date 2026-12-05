use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::{Mutex, PoisonError},
};

use symphonia::core::io::MediaSource;

pub(super) struct UnseekableSource<R> {
    reader: Mutex<R>,
}

impl<R> UnseekableSource<R> {
    pub(super) fn new(reader: R) -> Self {
        Self {
            reader: Mutex::new(reader),
        }
    }
}

impl<R: Read> Read for UnseekableSource<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.reader
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .read(buffer)
    }
}

impl<R> Seek for UnseekableSource<R> {
    fn seek(&mut self, _position: SeekFrom) -> io::Result<u64> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

impl<R: Read + Send> MediaSource for UnseekableSource<R> {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}
