//! Resolves the real client address behind Cloudflare without any framework, then shows the
//! provider registration used with Laravel Rust.
//!
//! ```shell
//! cargo run --example client_ip
//! ```
//!
//! In a real application register the provider in `src/app.rs`:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(laravel_cloudflare::CloudflareServiceProvider::default());
//! })
//! ```
//!
//! and set `LARAVEL_CLOUDFLARE_REPLACE_IP=true` so `request.ip()` is the visitor's address.

use std::net::IpAddr;

use laravel_cloudflare::{CloudflareServiceProvider, Ranges, client_ip};

fn main() {
    // The bundled snapshot needs no network. `CloudflareProxies::load` fetches the live lists.
    let cloudflare = Ranges::bundled();

    let edge: IpAddr = "173.245.48.10".parse().expect("a valid address");
    let intruder: IpAddr = "198.51.100.7".parse().expect("a valid address");

    // A connection from Cloudflare: believe CF-Connecting-IP.
    println!("{:?}", client_ip(edge, Some("203.0.113.9"), &cloudflare));
    // A connection from anywhere else: the header is forged, ignore it.
    println!("{:?}", client_ip(intruder, Some("203.0.113.9"), &cloudflare));

    println!("{:?}", CloudflareServiceProvider::default());
}
