use std::io;
use std::path::Path;

#[cfg(unix)]
pub(super) fn write_private_file(path: &Path, contents: &str) -> io::Result<()> {
    use std::fs::{OpenOptions, Permissions};
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    const PRIVATE_FILE_MODE: u32 = 0o600;

    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(PRIVATE_FILE_MODE)
        .open(path)?;
    file.set_permissions(Permissions::from_mode(PRIVATE_FILE_MODE))?;
    file.write_all(contents.as_bytes())
}

#[cfg(not(unix))]
pub(super) fn write_private_file(path: &Path, contents: &str) -> io::Result<()> {
    std::fs::write(path, contents)
}
