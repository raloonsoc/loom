use std::fmt;

const REDACTED: &str = "[REDACTED]";

#[derive(Clone, PartialEq, Eq)]
struct Password(String);

impl Password {
    fn new(password: impl Into<String>) -> Self {
        Self(password.into())
    }

    fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub username: String,
    password: Password,
}

impl Credentials {
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: Password::new(password),
        }
    }

    #[must_use]
    pub fn expose_password(&self) -> &str {
        self.password.expose()
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &self.password)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::Credentials;

    #[test]
    fn debug_does_not_expose_any_password_fragment() {
        let password = "s3cr3t";
        let credentials = Credentials::new("alice", password);
        let debug = format!("{credentials:?}");

        assert!(debug.contains("alice"));
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains(password));

        for fragment in password.chars().collect::<Vec<_>>().windows(3) {
            let fragment: String = fragment.iter().collect();
            assert!(
                !debug.contains(&fragment),
                "debug output leaked password fragment {fragment}"
            );
        }
    }

    #[test]
    fn exposes_the_password_only_through_the_named_accessor() {
        let credentials = Credentials::new("alice", "hunter2");

        assert_eq!(credentials.username, "alice");
        assert_eq!(credentials.expose_password(), "hunter2");
    }
}
