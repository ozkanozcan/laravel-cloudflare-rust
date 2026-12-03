//! Cloudflare's IP ranges and the real client IP behind Cloudflare, for
//! [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`CloudflareProxies`], [`Ranges`], [`client_ip`], [`Error`]) does not depend on any
//!   framework and compiles with `--no-default-features`.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config
//!   section, the [`CloudflareServiceProvider`], the cached [`CloudflareService`], the
//!   [`cloudflare_client_ip`](integration::cloudflare_client_ip) middleware, the `cloudflare:reload`
//!   and `cloudflare:view` commands and the optional daily scheduler hook.
//!
//! It is the Rust counterpart of the PHP package `monicahq/laravel-cloudflare`.

mod client;
mod error;
mod ranges;
mod real_ip;

#[cfg(feature = "laravel")]
pub mod integration;

pub use client::{ClientConfig, CloudflareProxies, DEFAULT_URL};
pub use error::{Error, Result};
pub use ranges::{BUNDLED_IPV4, BUNDLED_IPV6, IpVersion, Ranges};
pub use real_ip::{CONNECTING_IP_HEADER, client_ip};

#[cfg(feature = "laravel")]
pub use integration::{
    CloudflareClientIp, CloudflareConfig, CloudflareRequest, CloudflareService, CloudflareServiceProvider,
    trust_cloudflare_proxies,
};
