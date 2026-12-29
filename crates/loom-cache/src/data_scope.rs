const INSTALLED_FOLDER: &str = "loom";
const DEVELOPMENT_FOLDER: &str = "loom-dev";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataScope {
    Installed,
    Development,
}

impl DataScope {
    #[must_use]
    pub const fn folder_name(self) -> &'static str {
        match self {
            Self::Installed => INSTALLED_FOLDER,
            Self::Development => DEVELOPMENT_FOLDER,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DataScope;

    #[test]
    fn the_installed_app_keeps_its_folder() {
        assert_eq!(DataScope::Installed.folder_name(), "loom");
    }

    #[test]
    fn development_builds_use_their_own_folder() {
        assert_eq!(DataScope::Development.folder_name(), "loom-dev");
    }
}
