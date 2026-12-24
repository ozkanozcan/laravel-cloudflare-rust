# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-03

### Added

- Framework-independent core: `CloudflareProxies` (downloads `ips-v4` and `ips-v6`, strict validation),
  `Ranges` (CIDR set with `contains`, IPv4-mapped IPv6 aware), the bundled snapshot of Cloudflare's ranges and
  `client_ip`, which believes `CF-Connecting-IP` only from a trusted peer.
- Laravel Rust integration behind the `laravel` feature: the `laravelcloudflare` config section
  (`LARAVEL_CLOUDFLARE_*` variables), `CloudflareServiceProvider`, the cached `CloudflareService`, the
  `cloudflare_client_ip` middleware with `replace_ip`, kernel trusted proxies through `trust_cloudflare_proxies`,
  the `cloudflare:reload` and `cloudflare:view` commands, an optional daily scheduler hook and
  `get_proxies_using` (the PHP `LaravelCloudflare::getProxiesUsing`).
