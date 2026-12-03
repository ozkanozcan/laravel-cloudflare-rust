//! Typed errors, mirroring the `UnexpectedValueException` the PHP package throws.

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while loading Cloudflare's IP ranges.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The request never produced an answer (connection, timeout, TLS).
    #[error("Failed to load trust proxies from Cloudflare server: {0}")]
    Http(#[source] reqwest::Error),
    /// Cloudflare answered with a non-2xx status.
    #[error("Failed to load trust proxies from Cloudflare server: {url} answered HTTP {status}")]
    Status {
        /// The URL that was requested.
        url: String,
        /// The HTTP status code of the answer.
        status: u16,
    },
    /// A line of the answer, or a configured proxy, is neither an IP address nor a CIDR range.
    #[error("`{0}` isn't an IP address or network, such as `173.245.48.0/20`")]
    InvalidRange(String),
    /// The HTTP client could not be built.
    #[error("Invalid Cloudflare client configuration: {0}")]
    Config(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}
