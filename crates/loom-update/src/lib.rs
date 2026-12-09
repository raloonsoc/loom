mod digest;
mod error;
mod github;
mod platform;
mod release;
mod self_update;
#[cfg(unix)]
mod swap;
mod version;

pub use digest::{InvalidDigest, Sha256Digest};
pub use error::UpdateError;
pub use release::{AvailableUpdate, PreparedUpdate};
pub use self_update::SelfUpdate;
pub use version::{AppVersion, InvalidVersion};
