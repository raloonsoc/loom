use std::{
    io::{self, Read},
    num::NonZeroUsize,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::SyncSender,
    },
};

use super::StreamError;

pub(super) enum Message {
    Chunk(Vec<u8>),
    End,
    Failed(StreamError),
}

pub(super) struct Pump<R> {
    pub(super) body: R,
    pub(super) sender: SyncSender<Message>,
    pub(super) chunk_size: NonZeroUsize,
    pub(super) buffered: Arc<AtomicUsize>,
}

impl<R: Read> Pump<R> {
    pub(super) fn run(mut self) {
        loop {
            match self.next_message() {
                Message::Chunk(chunk) => {
                    if self.sender.send(Message::Chunk(chunk)).is_err() {
                        tracing::debug!("audio stream consumer dropped, stopping the reader");
                        return;
                    }
                }
                terminal => {
                    if self.sender.send(terminal).is_err() {
                        tracing::debug!("audio stream consumer dropped before the stream ended");
                    }
                    return;
                }
            }
        }
    }

    fn next_message(&mut self) -> Message {
        let mut chunk = vec![0; self.chunk_size.get()];
        match read_uninterrupted(&mut self.body, &mut chunk) {
            Ok(0) => Message::End,
            Ok(length) => {
                chunk.truncate(length);
                self.buffered.fetch_add(length, Ordering::Relaxed);
                Message::Chunk(chunk)
            }
            Err(error) => {
                let error = StreamError::from(error);
                tracing::warn!(%error, "audio stream body failed");
                Message::Failed(error)
            }
        }
    }
}

fn read_uninterrupted(body: &mut impl Read, chunk: &mut [u8]) -> io::Result<usize> {
    loop {
        match body.read(chunk) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            outcome => return outcome,
        }
    }
}
