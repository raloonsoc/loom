use crate::id::ServerId;
use crate::server_url::ServerUrl;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub id: ServerId,
    pub url: ServerUrl,
    pub username: String,
}
