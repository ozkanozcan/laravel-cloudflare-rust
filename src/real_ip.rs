//! Resolving the real client address behind Cloudflare.

use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;

use crate::ranges::Ranges;

/// The header Cloudflare adds with the address of the client that connected to it.
///
/// See <https://developers.cloudflare.com/fundamentals/reference/http-headers/#cf-connecting-ip>.
pub const CONNECTING_IP_HEADER: &str = "cf-connecting-ip";

/// The client address from `CF-Connecting-IP`, but only when the connection really comes from a
/// trusted proxy.
///
/// Any client can send a `CF-Connecting-IP` header, so it is believed only when `peer`, the address
/// of the TCP connection, is inside `trusted` (Cloudflare's ranges plus any proxy of your own in
/// front of the application). Returns `None` when the peer is not trusted, when there is no header,
/// or when the header is not an IP address; the caller keeps the peer address then.
#[must_use]
pub fn client_ip(peer: IpAddr, header: Option<&str>, trusted: &Ranges) -> Option<IpAddr> {
    if !trusted.contains(peer) {
        return None;
    }

    parse_header(header?)
}

fn parse_header(value: &str) -> Option<IpAddr> {
    let value = value.trim();

    IpAddr::from_str(value)
        .or_else(|_| SocketAddr::from_str(value).map(|address| address.ip()))
        .ok()
        .map(|ip| ip.to_canonical())
}
