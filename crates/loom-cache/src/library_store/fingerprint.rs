use std::fmt::{self, Debug, Write};

struct Fingerprint(blake3::Hasher);

impl Write for Fingerprint {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.update(text.as_bytes());
        Ok(())
    }
}

pub(super) fn fingerprint(edition: &str, items: &(impl Debug + ?Sized)) -> [u8; blake3::OUT_LEN] {
    let mut fingerprint = Fingerprint(blake3::Hasher::new());
    if write!(fingerprint, "{edition}{items:?}").is_err() {
        tracing::warn!("could not compare the library with its copy");
    }
    *fingerprint.0.finalize().as_bytes()
}
