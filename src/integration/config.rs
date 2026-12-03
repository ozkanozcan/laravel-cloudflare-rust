use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::client::ClientConfig;

/// The `laravelcloudflare` configuration section, read from the environment
/// (`config/laravelcloudflare.php` in the PHP package).
///
/// Override single fields in `src/app.rs` with
/// `config.section_mut::<CloudflareConfig>().replace_ip = true`.
#[derive(Debug, Clone, Section)]
pub struct CloudflareConfig {
    /// Enable or disable the middleware and the reload. When `false`, `cloudflare:reload` does nothing
    /// and the middleware passes every request through.
    #[env("LARAVEL_CLOUDFLARE_ENABLED", default = true)]
    pub enabled: bool,
    /// Replace the request IP with the value of the `CF-Connecting-IP` header, for requests that really
    /// come from Cloudflare. The provider registers the global middleware only when this is on.
    #[env("LARAVEL_CLOUDFLARE_REPLACE_IP", default = false)]
    pub replace_ip: bool,
    /// Trust Cloudflare's ranges at the kernel level (`X-Forwarded-*` headers) using the ranges bundled
    /// with this crate plus `proxies`. Off by default, because the bundled list is a snapshot.
    #[env("LARAVEL_CLOUDFLARE_TRUST_PROXIES", default = false)]
    pub trust_proxies: bool,
    /// Key used in the cache to store the proxies.
    #[env("LARAVEL_CLOUDFLARE_CACHE", default = "cloudflare.proxies")]
    pub cache: String,
    /// How long cached proxies stay valid. The PHP package stores them forever; the Laravel Rust cache
    /// needs a lifetime, so the default is 30 days and `cloudflare:reload` renews it.
    #[env("LARAVEL_CLOUDFLARE_CACHE_TTL", seconds, default = 2_592_000)]
    pub cache_ttl: ExactDuration,
    /// Cloudflare main URL (`laravelcloudflare.url`).
    #[env("LARAVEL_CLOUDFLARE_URL", default = "https://www.cloudflare.com")]
    pub url: String,
    /// Path of the IPv4 list (`laravelcloudflare.ipv4-path`).
    #[env("LARAVEL_CLOUDFLARE_IPV4_PATH", default = "ips-v4")]
    pub ipv4_path: String,
    /// Path of the IPv6 list (`laravelcloudflare.ipv6-path`).
    #[env("LARAVEL_CLOUDFLARE_IPV6_PATH", default = "ips-v6")]
    pub ipv6_path: String,
    /// Request timeout.
    #[env("LARAVEL_CLOUDFLARE_TIMEOUT", seconds, default = 10)]
    pub timeout: ExactDuration,
    /// Connect timeout.
    #[env("LARAVEL_CLOUDFLARE_CONNECT_TIMEOUT", seconds, default = 5)]
    pub connect_timeout: ExactDuration,
    /// Extra trusted proxies (addresses or CIDR ranges), comma separated: a load balancer between
    /// Cloudflare and the application. The counterpart of `TrustProxies::$alwaysTrustProxies`.
    #[env("LARAVEL_CLOUDFLARE_PROXIES", separator = ",")]
    pub proxies: Vec<String>,
    /// Register `cloudflare:reload` in the scheduler. The PHP package only suggests it in its README.
    #[env("LARAVEL_CLOUDFLARE_SCHEDULE", default = false)]
    pub schedule: bool,
}

impl CloudflareConfig {
    /// The framework-independent client settings for this section.
    #[must_use]
    pub fn client_config(&self) -> ClientConfig {
        ClientConfig {
            url: self.url.clone(),
            ipv4_path: self.ipv4_path.clone(),
            ipv6_path: self.ipv6_path.clone(),
            timeout: self.timeout.into(),
            connect_timeout: self.connect_timeout.into(),
        }
    }
}
