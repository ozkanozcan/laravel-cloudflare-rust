//! A set of IP networks and the Cloudflare snapshot bundled with the crate.

use std::net::IpAddr;
use std::str::FromStr;

use ipnet::IpNet;

use crate::error::{Error, Result};

/// Which Cloudflare lists to load, like `CloudflareProxies::IP_VERSION_*` in the PHP package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IpVersion {
    /// Only the IPv4 list (`IP_VERSION_4`).
    V4,
    /// Only the IPv6 list (`IP_VERSION_6`).
    V6,
    /// Both lists (`IP_VERSION_ANY`).
    #[default]
    Any,
}

impl IpVersion {
    /// Whether the IPv4 list is wanted.
    #[must_use]
    pub const fn includes_v4(self) -> bool {
        matches!(self, Self::V4 | Self::Any)
    }

    /// Whether the IPv6 list is wanted.
    #[must_use]
    pub const fn includes_v6(self) -> bool {
        matches!(self, Self::V6 | Self::Any)
    }
}

/// Cloudflare's IPv4 ranges from <https://www.cloudflare.com/ips-v4>, as of 2026-12-03.
pub const BUNDLED_IPV4: [&str; 15] = [
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
];

/// Cloudflare's IPv6 ranges from <https://www.cloudflare.com/ips-v6>, as of 2026-12-03.
pub const BUNDLED_IPV6: [&str; 7] = [
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

/// A set of IP networks, such as Cloudflare's proxies.
///
/// Parsing is strict: a line that is not an IP address or CIDR range is an error, so a broken answer
/// never silently shrinks the trusted set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ranges {
    networks: Vec<IpNet>,
}

impl Ranges {
    /// An empty set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The Cloudflare ranges bundled with this release ([`BUNDLED_IPV4`] and [`BUNDLED_IPV6`]).
    ///
    /// Use them as a fallback when the live list cannot be fetched.
    #[must_use]
    pub fn bundled() -> Self {
        let networks = BUNDLED_IPV4
            .iter()
            .chain(BUNDLED_IPV6.iter())
            .filter_map(|range| IpNet::from_str(range).ok())
            .collect();

        Self { networks }
    }

    /// Parse addresses and CIDR ranges. A bare address becomes a single-host network.
    ///
    /// Blank entries are skipped and surrounding whitespace is trimmed.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidRange`] with the first entry that is neither an address nor a range.
    pub fn parse<I, S>(entries: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut ranges = Self::new();

        for entry in entries {
            let entry = entry.as_ref().trim();

            if entry.is_empty() {
                continue;
            }

            ranges.networks.push(parse_network(entry)?);
        }

        Ok(ranges)
    }

    /// Parse a response body with one range per line, as Cloudflare serves it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidRange`] with the first line that is neither an address nor a range.
    pub fn from_text(text: &str) -> Result<Self> {
        Self::parse(text.lines())
    }

    /// Whether `ip` falls inside any network. An IPv4 address written as IPv6
    /// (`::ffff:173.245.48.1`) matches the IPv4 networks.
    #[must_use]
    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();

        self.networks.iter().any(|network| network.contains(&ip))
    }

    /// Add every network of `other`, skipping duplicates (the PHP middleware merges and uniques).
    pub fn extend(&mut self, other: &Self) {
        for network in &other.networks {
            if !self.networks.contains(network) {
                self.networks.push(*network);
            }
        }
    }

    /// The networks in this set.
    #[must_use]
    pub fn networks(&self) -> &[IpNet] {
        &self.networks
    }

    /// The networks as text, in the form `Ranges::parse` and `MiddlewareConfig::trust_proxies` accept.
    #[must_use]
    pub fn to_strings(&self) -> Vec<String> {
        self.networks.iter().map(ToString::to_string).collect()
    }

    /// How many networks the set holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.networks.len()
    }

    /// Whether the set is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.networks.is_empty()
    }
}

fn parse_network(entry: &str) -> Result<IpNet> {
    IpNet::from_str(entry)
        .or_else(|_| IpAddr::from_str(entry).map(IpNet::from))
        .map_err(|_| Error::InvalidRange(entry.to_owned()))
}
