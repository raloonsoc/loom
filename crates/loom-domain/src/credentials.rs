use std::fmt;

const REDACTED: &str = "[REDACTED]";

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    #[must_use]
    pub fn new(secret: impl Into<String>) -> Self {
        Self(secret.into())
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Credentials {
    Password { username: String, password: Secret },
    ApiKey(Secret),
}

impl Credentials {
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self::Password {
            username: username.into(),
            password: Secret::new(password),
        }
    }

    #[must_use]
    pub fn api_key(key: impl Into<String>) -> Self {
        Self::ApiKey(Secret::new(key))
    }

    #[must_use]
    pub fn expose_secret(&self) -> &str {
        match self {
            Self::Password { password, .. } => password.expose(),
            Self::ApiKey(key) => key.expose(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Credentials;

    fn assert_hides(debug: &str, secret: &str) {
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains(secret));

        for fragment in secret.chars().collect::<Vec<_>>().windows(3) {
            let fragment: String = fragment.iter().collect();
            assert!(
                !debug.contains(&fragment),
                "debug output leaked secret fragment {fragment}"
            );
        }
    }

    #[test]
    fn debug_does_not_expose_any_password_fragment() {
        let password = "s3cr3t";
        let debug = format!("{:?}", Credentials::new("alice", password));

        assert!(debug.contains("alice"));
        assert_hides(&debug, password);
    }

    #[test]
    fn debug_does_not_expose_any_api_key_fragment() {
        let key = "nd-9f8e7d6c5b4a";
        let debug = format!("{:?}", Credentials::api_key(key));

        assert_hides(&debug, key);
    }

    #[test]
    fn exposes_the_secret_only_through_the_named_accessor() {
        assert_eq!(
            Credentials::new("alice", "hunter2").expose_secret(),
            "hunter2"
        );
        assert_eq!(Credentials::api_key("nd-key").expose_secret(), "nd-key");
    }
}
