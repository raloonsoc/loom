use std::fs::{self, File};
use std::path::Path;

use flate2::read::GzDecoder;

use crate::error::UpdateError;

pub(crate) fn unpack(archive: &Path, into: &Path) -> Result<(), UpdateError> {
    fs::create_dir_all(into)?;
    tar::Archive::new(GzDecoder::new(File::open(archive)?)).unpack(into)?;
    Ok(())
}

pub(crate) fn replace(
    current: &Path,
    replacement: &Path,
    backup: &Path,
    payload_name: &'static str,
) -> Result<(), UpdateError> {
    if !replacement.exists() {
        return Err(UpdateError::MissingPayload(payload_name));
    }
    fs::rename(current, backup)?;
    if let Err(error) = fs::rename(replacement, current) {
        fs::rename(backup, current)?;
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::{replace, unpack};
    use crate::error::UpdateError;

    const EXECUTABLE: u32 = 0o755;
    const PERMISSION_BITS: u32 = 0o777;
    const PAYLOAD: &str = "loom/loom";

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("loom-swap-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            let _ = fs::create_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn archive_with_executable(path: &Path, contents: &[u8]) -> std::io::Result<()> {
        let mut builder =
            tar::Builder::new(GzEncoder::new(File::create(path)?, Compression::fast()));
        let mut header = tar::Header::new_gnu();
        header.set_size(u64::try_from(contents.len()).unwrap_or_default());
        header.set_mode(EXECUTABLE);
        header.set_cksum();
        builder.append_data(&mut header, PAYLOAD, contents)?;
        builder.into_inner()?.finish()?;
        Ok(())
    }

    #[test]
    fn unpacks_a_release_archive_keeping_the_executable_bit() {
        let scratch = Scratch::new("unpack");
        let archive = scratch.0.join("loom.tar.gz");
        assert!(archive_with_executable(&archive, b"new loom").is_ok());

        let unpacked = unpack(&archive, &scratch.0.join("unpacked"));

        assert!(unpacked.is_ok());
        let binary = scratch.0.join("unpacked").join(PAYLOAD);
        assert_eq!(fs::read(&binary).ok().as_deref(), Some(&b"new loom"[..]));
        let mode = fs::metadata(&binary).map(|metadata| metadata.permissions().mode());
        assert_eq!(
            mode.ok().map(|mode| mode & PERMISSION_BITS),
            Some(EXECUTABLE)
        );
    }

    #[test]
    fn replaces_the_installed_copy_and_keeps_the_old_one_aside() {
        let scratch = Scratch::new("replace");
        let current = scratch.0.join("loom");
        let replacement = scratch.0.join("new-loom");
        let backup = scratch.0.join("loom.previous");
        assert!(fs::write(&current, "old").is_ok());
        assert!(fs::write(&replacement, "new").is_ok());

        let replaced = replace(&current, &replacement, &backup, PAYLOAD);

        assert!(replaced.is_ok());
        assert_eq!(fs::read_to_string(&current).ok().as_deref(), Some("new"));
        assert_eq!(fs::read_to_string(&backup).ok().as_deref(), Some("old"));
    }

    #[test]
    fn leaves_the_installed_copy_untouched_when_the_archive_lacks_the_app() {
        let scratch = Scratch::new("missing");
        let current = scratch.0.join("loom");
        assert!(fs::write(&current, "old").is_ok());

        let replaced = replace(
            &current,
            &scratch.0.join("absent"),
            &scratch.0.join("loom.previous"),
            PAYLOAD,
        );

        assert!(matches!(
            replaced,
            Err(UpdateError::MissingPayload(PAYLOAD))
        ));
        assert_eq!(fs::read_to_string(&current).ok().as_deref(), Some("old"));
    }
}
