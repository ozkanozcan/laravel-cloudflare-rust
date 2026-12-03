//! The HTTP client that downloads Cloudflare's IP lists.

use std::sync::Once;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::ranges::{IpVersion, Ranges};

/// Cloudflare's main URL (`laravelcloudflare.url`).
pub const DEFAULT_URL: &str = "https://www.cloudflare.com";

/// Where the lists are fetched from and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    /// Cloudflare main URL. A trailing slash is optional.
    pub url: String,
    /// Path of the IPv4 list (`laravelcloudflare.ipv4-path`).
    pub ipv4_path: String,
    /// Path of the IPv6 list (`laravelcloudflare.ipv6-path`).
    pub ipv6_path: String,
    /// Request timeout.
    pub timeout: Duration,
    /// Connect timeout.
    pub connect_timeout: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            url: DEFAULT_URL.to_owned(),
            ipv4_path: "ips-v4".to_owned(),
            ipv6_path: "ips-v6".to_owned(),
            timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(5),
        }
    }
}

/// Downloads Cloudflare's proxy lists, the counterpart of `Monicahq\Cloudflare\CloudflareProxies`.
///
/// ```no_run
/// # async fn demo() -> Result<(), laravel_cloudflare::Error> {
/// use laravel_cloudflare::{CloudflareProxies, IpVersion};
///
/// let proxies = CloudflareProxies::default_client()?;
/// let lines = proxies.load(IpVersion::Any).await?;
/// # let _ = lines;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct CloudflareProxies {
    config: ClientConfig,
    client: reqwest::Client,
}

impl CloudflareProxies {
    /// Build a client for `config`.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built.
    pub fn new(config: ClientConfig) -> Result<Self> {
        install_tls_provider();

        let client = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            .build()
            .map_err(|error| Error::Config(error.without_url().to_string()))?;

        Ok(Self { config, client })
    }

    /// A client with the default configuration (`https://www.cloudflare.com`).
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built.
    pub fn default_client() -> Result<Self> {
        Self::new(ClientConfig::default())
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Retrieve the proxy list as validated `address/prefix` lines, IPv4 first, then IPv6.
    ///
    /// # Errors
    ///
    /// [`Error::Http`] or [`Error::Status`] when Cloudflare cannot be reached or refuses,
    /// [`Error::InvalidRange`] when an answer line is not a network.
    pub async fn load(&self, version: IpVersion) -> Result<Vec<String>> {
        let mut proxies = Vec::new();

        if version.includes_v4() {
            proxies.extend(self.retrieve(&self.config.ipv4_path).await?);
        }

        if version.includes_v6() {
            proxies.extend(self.retrieve(&self.config.ipv6_path).await?);
        }

        Ok(proxies)
    }

    /// Like [`load`](Self::load), parsed into [`Ranges`].
    ///
    /// # Errors
    ///
    /// The same as [`load`](Self::load).
    pub async fn load_ranges(&self, version: IpVersion) -> Result<Ranges> {
        Ranges::parse(self.load(version).await?)
    }

    /// The URL of one list: the base URL with exactly one slash, then the path.
    #[must_use]
    pub fn endpoint(&self, path: &str) -> String {
        format!(
            "{}/{}",
            self.config.url.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    }

    async fn retrieve(&self, path: &str) -> Result<Vec<String>> {
        let url = self.endpoint(path);
        let response = self.client.get(&url).send().await?;
        let status = response.status();

        if !status.is_success() {
            return Err(Error::Status {
                url,
                status: status.as_u16(),
            });
        }

        let body = response.text().await?;
        let ranges = Ranges::from_text(&body)?;

        Ok(ranges.to_strings())
    }
}

#[allow(deprecated)]
fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one.
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}
