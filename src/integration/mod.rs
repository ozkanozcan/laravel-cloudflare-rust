//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::CloudflareProxies`], [`crate::Ranges`], [`crate::client_ip`]) never depends on it.

mod command;
mod config;
mod middleware;
mod provider;
mod service;

pub use config::CloudflareConfig;
pub use middleware::{CloudflareClientIp, CloudflareRequest, cloudflare_client_ip, trust_cloudflare_proxies};
pub use provider::CloudflareServiceProvider;
pub use service::CloudflareService;
