use std::num::NonZeroUsize;

const DEFAULT_CHUNK_SIZE: NonZeroUsize = NonZeroUsize::new(16 * 1024).unwrap();
const DEFAULT_CHUNK_COUNT: NonZeroUsize = NonZeroUsize::new(128).unwrap();
const CHUNKS_OUTSIDE_THE_QUEUE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferCapacity {
    pub chunk_size: NonZeroUsize,
    pub chunk_count: NonZeroUsize,
}

impl BufferCapacity {
    #[must_use]
    pub const fn max_buffered_bytes(self) -> usize {
        self.chunk_size.get().saturating_mul(
            self.chunk_count
                .get()
                .saturating_add(CHUNKS_OUTSIDE_THE_QUEUE),
        )
    }
}

impl Default for BufferCapacity {
    fn default() -> Self {
        Self {
            chunk_size: DEFAULT_CHUNK_SIZE,
            chunk_count: DEFAULT_CHUNK_COUNT,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::BufferCapacity;

    const CHUNK_SIZE: NonZeroUsize = NonZeroUsize::new(1024).unwrap();
    const CHUNK_COUNT: NonZeroUsize = NonZeroUsize::new(4).unwrap();

    #[test]
    fn bounds_memory_to_the_queue_plus_the_chunks_held_by_each_thread() {
        let capacity = BufferCapacity {
            chunk_size: CHUNK_SIZE,
            chunk_count: CHUNK_COUNT,
        };

        assert_eq!(capacity.max_buffered_bytes(), 6 * 1024);
    }
}
