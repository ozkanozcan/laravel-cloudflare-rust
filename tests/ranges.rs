//! Pure unit tests: range parsing, matching, the bundled snapshot and the `CF-Connecting-IP` rules.

use std::net::IpAddr;

use laravel_cloudflare::{BUNDLED_IPV4, BUNDLED_IPV6, CONNECTING_IP_HEADER, Error, IpVersion, Ranges, client_ip};

fn ip(text: &str) -> IpAddr {
    text.parse().expect("a valid address")
}

#[test]
fn parses_cidr_ranges_and_bare_addresses() {
    let ranges = Ranges::parse(["173.245.48.0/20", " 2400:cb00::/32 ", "", "10.1.2.3"]).unwrap();

    assert_eq!(ranges.len(), 3);
    assert!(ranges.contains(ip("173.245.48.9")));
    assert!(ranges.contains(ip("2400:cb00::1")));
    assert!(ranges.contains(ip("10.1.2.3")));
    assert!(!ranges.contains(ip("10.1.2.4")));
}

#[test]
fn an_invalid_entry_is_an_error_naming_it() {
    let error = Ranges::parse(["173.245.48.0/20", "proxy.internal"]).unwrap_err();

    assert!(matches!(&error, Error::InvalidRange(entry) if entry == "proxy.internal"));
    assert!(error.to_string().contains("proxy.internal"));
}

#[test]
fn from_text_handles_crlf_and_blank_lines() {
    let ranges = Ranges::from_text("173.245.48.0/20\r\n\r\n103.21.244.0/22\n").unwrap();

    assert_eq!(ranges.to_strings(), ["173.245.48.0/20", "103.21.244.0/22"]);
}

#[test]
fn an_empty_text_is_an_empty_set() {
    let ranges = Ranges::from_text("").unwrap();

    assert!(ranges.is_empty());
    assert!(!ranges.contains(ip("173.245.48.1")));
}

#[test]
fn ipv4_written_as_ipv6_matches_the_ipv4_networks() {
    let ranges = Ranges::bundled();

    assert!(ranges.contains(ip("::ffff:173.245.48.1")));
    assert!(!ranges.contains(ip("::ffff:198.51.100.1")));
}

#[test]
fn the_bundled_snapshot_has_every_cloudflare_range() {
    let ranges = Ranges::bundled();

    assert_eq!(ranges.len(), BUNDLED_IPV4.len() + BUNDLED_IPV6.len());
    assert!(ranges.contains(ip("104.16.0.1")));
    assert!(ranges.contains(ip("2606:4700::1111")));
    assert!(!ranges.contains(ip("8.8.8.8")));
    assert!(!ranges.contains(ip("2001:4860:4860::8888")));
}

#[test]
fn extend_skips_duplicates() {
    let mut ranges = Ranges::parse(["10.0.0.0/8"]).unwrap();

    ranges.extend(&Ranges::parse(["10.0.0.0/8", "192.168.0.0/16"]).unwrap());

    assert_eq!(ranges.to_strings(), ["10.0.0.0/8", "192.168.0.0/16"]);
}

#[test]
fn ip_version_selects_lists() {
    assert!(IpVersion::V4.includes_v4() && !IpVersion::V4.includes_v6());
    assert!(!IpVersion::V6.includes_v4() && IpVersion::V6.includes_v6());
    assert!(IpVersion::Any.includes_v4() && IpVersion::Any.includes_v6());
    assert_eq!(IpVersion::default(), IpVersion::Any);
}

#[test]
fn the_header_is_believed_only_from_a_cloudflare_peer() {
    let cloudflare = Ranges::bundled();

    assert_eq!(
        client_ip(ip("173.245.48.10"), Some("203.0.113.9"), &cloudflare),
        Some(ip("203.0.113.9"))
    );
    assert_eq!(client_ip(ip("198.51.100.7"), Some("203.0.113.9"), &cloudflare), None);
}

#[test]
fn a_missing_or_invalid_header_gives_nothing() {
    let cloudflare = Ranges::bundled();
    let edge = ip("173.245.48.10");

    assert_eq!(client_ip(edge, None, &cloudflare), None);
    assert_eq!(client_ip(edge, Some("not-an-ip"), &cloudflare), None);
    assert_eq!(client_ip(edge, Some(""), &cloudflare), None);
}

#[test]
fn the_header_value_is_trimmed_and_canonical() {
    let cloudflare = Ranges::bundled();
    let edge = ip("2606:4700::1");

    assert_eq!(
        client_ip(edge, Some(" 2001:db8::7 "), &cloudflare),
        Some(ip("2001:db8::7"))
    );
    assert_eq!(
        client_ip(edge, Some("::ffff:203.0.113.9"), &cloudflare),
        Some(ip("203.0.113.9"))
    );
}

#[test]
fn your_own_proxy_in_front_of_the_app_can_be_trusted_too() {
    let mut trusted = Ranges::bundled();
    trusted.extend(&Ranges::parse(["10.0.0.0/8"]).unwrap());

    assert_eq!(
        client_ip(ip("10.4.4.4"), Some("203.0.113.9"), &trusted),
        Some(ip("203.0.113.9"))
    );
}

#[test]
fn the_header_name_is_lowercase_for_http() {
    assert_eq!(CONNECTING_IP_HEADER, "cf-connecting-ip");
}
