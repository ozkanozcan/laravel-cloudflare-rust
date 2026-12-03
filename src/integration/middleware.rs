use std::net::{IpAddr, SocketAddr};

use ::laravel::axum::extract::ConnectInfo;
use ::laravel::container::Inject;
use ::laravel::http::{MiddlewareConfig, Next, Request, Response, middleware};

use crate::error::{Error, Result};
use crate::integration::service::CloudflareService;
use crate::ranges::Ranges;
use crate::real_ip::{CONNECTING_IP_HEADER, client_ip};

/// The client address Cloudflare reported in `CF-Connecting-IP`, stored in the request extensions by
/// [`cloudflare_client_ip`] when the connection really came from Cloudflare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudflareClientIp(pub IpAddr);

/// Reads what [`cloudflare_client_ip`] found.
pub trait CloudflareRequest {
    /// The address from `CF-Connecting-IP`, when the request came through Cloudflare and the
    /// middleware ran. `None` otherwise.
    fn cloudflare_ip(&self) -> Option<IpAddr>;

    /// Whether the request came through Cloudflare (the connection was from a Cloudflare range and
    /// carried a valid `CF-Connecting-IP`).
    fn behind_cloudflare(&self) -> bool {
        self.cloudflare_ip().is_some()
    }

    /// The real client address: the Cloudflare one when there is one, otherwise `request.ip()`.
    fn real_ip(&self) -> IpAddr;
}

impl CloudflareRequest for Request {
    fn cloudflare_ip(&self) -> Option<IpAddr> {
        self.extension::<CloudflareClientIp>().map(|client| client.0)
    }

    fn real_ip(&self) -> IpAddr {
        self.cloudflare_ip().unwrap_or_else(|| self.ip())
    }
}

/// The counterpart of the PHP `TrustProxies` middleware.
///
/// - The TCP peer is compared with Cloudflare's ranges (from the cache, loaded on a miss) plus
///   `LARAVEL_CLOUDFLARE_PROXIES`.
/// - A trusted peer's `CF-Connecting-IP` becomes the [`CloudflareClientIp`] extension and, when
///   `LARAVEL_CLOUDFLARE_REPLACE_IP` is on, the address `request.ip()` returns (the PHP
///   `replace_ip` option, which overwrites `REMOTE_ADDR`).
/// - From any other peer the header is removed, so a client cannot forge it.
///
/// The provider registers it as global middleware when `replace_ip` is on. To use it without
/// replacing `request.ip()`, append it yourself and read [`CloudflareRequest::cloudflare_ip`]:
///
/// ```ignore
/// .with_middleware(|middleware, _| {
///     middleware.append(laravel_cloudflare::integration::cloudflare_client_ip);
/// })
/// ```
///
/// When the kernel already trusts Cloudflare (see [`trust_cloudflare_proxies`]), it derives
/// `request.ip()` from `X-Forwarded-For` and that value wins over the replaced address; the two
/// agree for real Cloudflare traffic.
#[middleware]
pub async fn cloudflare_client_ip(cloudflare: Inject<CloudflareService>, mut request: Request, next: Next) -> Response {
    if !cloudflare.enabled() {
        return next.run(request).await;
    }

    let Some(connection) = request.extension::<ConnectInfo<SocketAddr>>().map(|info| info.0) else {
        return next.run(request).await;
    };

    let ranges = cloudflare.ranges().await;
    let peer = connection.ip().to_canonical();
    let header = request.header(CONNECTING_IP_HEADER).map(str::to_owned);

    match client_ip(peer, header.as_deref(), &ranges) {
        Some(client) => {
            request.extensions_mut().insert(CloudflareClientIp(client));

            if cloudflare.replace_ip() {
                request
                    .extensions_mut()
                    .insert(ConnectInfo(SocketAddr::new(client, connection.port())));
            }
        }
        None if !ranges.contains(peer) => {
            request.headers_mut().remove(CONNECTING_IP_HEADER);
        }
        None => {}
    }

    next.run(request).await
}

/// Trust the given ranges at the kernel level, so `X-Forwarded-*` headers from Cloudflare are
/// believed and `request.ip()` is the client address. The counterpart of
/// `TrustProxies::at([...Cloudflare ranges...])`.
///
/// Laravel Rust applies trusted proxies once, before any middleware, and synchronously, so this
/// takes ranges you already have: usually [`Ranges::bundled`] merged with your own proxies.
///
/// ```ignore
/// use laravel_cloudflare::{Ranges, trust_cloudflare_proxies};
///
/// .with_middleware(|middleware, _| {
///     trust_cloudflare_proxies(middleware, &Ranges::bundled()).ok();
/// })
/// ```
///
/// Or set `LARAVEL_CLOUDFLARE_TRUST_PROXIES=true` and let the provider do it.
///
/// # Errors
///
/// [`Error::InvalidRange`] when the kernel rejects a range.
pub fn trust_cloudflare_proxies(middleware: &mut MiddlewareConfig, ranges: &Ranges) -> Result<()> {
    middleware
        .try_trust_proxies(ranges.to_strings())
        .map(|_| ())
        .map_err(|error| Error::InvalidRange(error.to_string()))
}
