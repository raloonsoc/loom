use std::fmt::{self, Write};

const REDACTED: &str = "[REDACTED]";
const QUERY_SEPARATOR: &str = "?";
const PARAMETER_SEPARATOR: &str = "&";
const NAME_VALUE_SEPARATOR: &str = "=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visibility {
    Public,
    Secret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SecretDisplay {
    Revealed,
    Redacted,
}

#[derive(Clone, PartialEq, Eq)]
struct Parameter {
    name: String,
    value: String,
    visibility: Visibility,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AuthenticatedUrl {
    base: String,
    parameters: Vec<Parameter>,
}

impl AuthenticatedUrl {
    #[must_use]
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            parameters: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_parameter(self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.push(name, value, Visibility::Public)
    }

    #[must_use]
    pub fn with_secret(self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.push(name, value, Visibility::Secret)
    }

    #[must_use]
    fn push(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
        visibility: Visibility,
    ) -> Self {
        self.parameters.push(Parameter {
            name: name.into(),
            value: value.into(),
            visibility,
        });
        self
    }

    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn expose_parameters(&self) -> impl Iterator<Item = (&str, &str)> {
        self.parameters
            .iter()
            .map(|parameter| (parameter.name.as_str(), parameter.value.as_str()))
    }

    #[must_use]
    pub fn expose(&self) -> String {
        self.render(SecretDisplay::Revealed)
    }

    fn render(&self, secrets: SecretDisplay) -> String {
        if self.parameters.is_empty() {
            return self.base.clone();
        }

        let query = self
            .parameters
            .iter()
            .map(|parameter| {
                let name = percent_encode(&parameter.name);
                match (parameter.visibility, secrets) {
                    (Visibility::Secret, SecretDisplay::Redacted) => {
                        format!("{name}{NAME_VALUE_SEPARATOR}{REDACTED}")
                    }
                    _ => format!(
                        "{name}{NAME_VALUE_SEPARATOR}{}",
                        percent_encode(&parameter.value)
                    ),
                }
            })
            .collect::<Vec<_>>()
            .join(PARAMETER_SEPARATOR);

        format!("{base}{QUERY_SEPARATOR}{query}", base = self.base)
    }
}

impl fmt::Display for AuthenticatedUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.render(SecretDisplay::Redacted))
    }
}

impl fmt::Debug for AuthenticatedUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .fold(String::with_capacity(value.len()), |mut encoded, byte| {
            if is_unreserved(byte) {
                encoded.push(char::from(byte));
            } else {
                let _ = write!(encoded, "%{byte:02X}");
            }
            encoded
        })
}

const fn is_unreserved(byte: u8) -> bool {
    matches!(
        byte,
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~'
    )
}

#[cfg(test)]
mod tests {
    use super::AuthenticatedUrl;

    const BASE: &str = "https://music.example.com/rest/stream";
    const TRACK: &str = "track-42";
    const USERNAME: &str = "alice";
    const SALT: &str = "0123456789abcdef0123456789abcdef";
    const TOKEN: &str = "fedcba9876543210fedcba9876543210";

    fn authenticated_url() -> AuthenticatedUrl {
        AuthenticatedUrl::new(BASE)
            .with_parameter("id", TRACK)
            .with_parameter("v", "1.16.1")
            .with_secret("u", USERNAME)
            .with_secret("s", SALT)
            .with_secret("t", TOKEN)
    }

    #[test]
    fn exposes_the_track_id_and_every_authentication_parameter() {
        let exposed = authenticated_url().expose();

        assert!(exposed.starts_with(BASE));
        assert!(exposed.contains("id=track-42"));
        assert!(exposed.contains("u=alice"));
        assert!(exposed.contains(&format!("s={SALT}")));
        assert!(exposed.contains(&format!("t={TOKEN}")));
    }

    #[test]
    fn display_redacts_every_secret_value() {
        let displayed = authenticated_url().to_string();

        assert!(displayed.contains("[REDACTED]"));
        assert!(displayed.contains("id=track-42"));
        assert!(!displayed.contains(USERNAME));
        assert!(!displayed.contains(SALT));
        assert!(!displayed.contains(TOKEN));
    }

    #[test]
    fn debug_redacts_every_secret_value() {
        let debugged = format!("{:?}", authenticated_url());

        assert!(debugged.contains("[REDACTED]"));
        assert!(debugged.contains("id=track-42"));
        assert!(!debugged.contains(USERNAME));
        assert!(!debugged.contains(SALT));
        assert!(!debugged.contains(TOKEN));
    }

    #[test]
    fn keeps_the_parameter_order() {
        let exposed = authenticated_url().expose();
        let expected = format!("{BASE}?id=track-42&v=1.16.1&u=alice&s={SALT}&t={TOKEN}");

        assert_eq!(exposed, expected);
    }

    #[test]
    fn exposes_the_base_without_any_parameter() {
        assert_eq!(authenticated_url().base(), BASE);
    }

    #[test]
    fn exposes_every_parameter_in_order_with_its_secret_value() {
        let url = authenticated_url();
        let parameters: Vec<_> = url.expose_parameters().collect();

        assert_eq!(
            parameters,
            [
                ("id", TRACK),
                ("v", "1.16.1"),
                ("u", USERNAME),
                ("s", SALT),
                ("t", TOKEN),
            ]
        );
    }

    #[test]
    fn percent_encodes_reserved_and_non_ascii_characters() {
        let url = AuthenticatedUrl::new(BASE)
            .with_parameter("name", "a b&c=d:e")
            .with_parameter("artist", "Sigur Rós / 東京");

        let exposed = url.expose();

        assert!(exposed.contains("name=a%20b%26c%3Dd%3Ae"));
        assert!(exposed.contains("artist=Sigur%20R%C3%B3s%20%2F%20%E6%9D%B1%E4%BA%AC"));
    }

    #[test]
    fn percent_encodes_parameter_names() {
        let url = AuthenticatedUrl::new(BASE).with_parameter("odd name", "value");

        assert!(url.expose().contains("odd%20name=value"));
    }

    #[test]
    fn keeps_unreserved_characters_unencoded() {
        let url = AuthenticatedUrl::new(BASE).with_parameter("plain", "AZaz09-._~");

        assert!(url.expose().contains("plain=AZaz09-._~"));
    }

    #[test]
    fn redacted_urls_are_equal_when_their_parameters_are_equal() {
        assert_eq!(authenticated_url(), authenticated_url());
    }
}
