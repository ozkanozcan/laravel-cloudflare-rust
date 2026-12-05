# laravel-cloudflare

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

The Laravel Rust counterpart of [monicahq/laravel-cloudflare](https://github.com/monicahq/laravel-cloudflare)
(created by Alexis Saettler and Ogün Karakuş, MIT licensed): fetch Cloudflare's IP ranges, cache them, reload them
on a schedule, and get the real client IP only when the request really comes through Cloudflare.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code lives in the `integration` module behind the `laravel` feature, so a framework change only touches that layer.
> The range client and the IP rules do not depend on the framework.

## Installation

```shell
cargo add laravel-cloudflare
```

Use only the client and the IP rules, without Laravel Rust:

```shell
cargo add laravel-cloudflare --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_cloudflare::CloudflareServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(CloudflareServiceProvider::default());
})
```

The provider registers the `laravelcloudflare` config section, a `CloudflareService` singleton, the
`cloudflare:reload` and `cloudflare:view` commands, and (depending on the settings below) the client IP middleware,
the kernel trusted proxies and a daily reload.

## Configuration

Settings come from the environment. The names match the PHP package where it has one:

| Variable | Default | Meaning |
| --- | --- | --- |
| `LARAVEL_CLOUDFLARE_ENABLED` | `true` | `false` turns the middleware and the reload into no-ops (use it in tests). |
| `LARAVEL_CLOUDFLARE_REPLACE_IP` | `false` | `request.ip()` becomes the `CF-Connecting-IP` value for requests from Cloudflare. Registers the global middleware. |
| `LARAVEL_CLOUDFLARE_TRUST_PROXIES` | `false` | Trust the bundled Cloudflare ranges plus `LARAVEL_CLOUDFLARE_PROXIES` at the kernel level. |
| `LARAVEL_CLOUDFLARE_PROXIES` | empty | Extra trusted proxies, comma separated (a load balancer between Cloudflare and the app). |
| `LARAVEL_CLOUDFLARE_CACHE` | `cloudflare.proxies` | Cache key for the ranges. |
| `LARAVEL_CLOUDFLARE_CACHE_TTL` | `2592000` | Seconds the cached ranges stay valid (30 days). `cloudflare:reload` renews them. |
| `LARAVEL_CLOUDFLARE_URL` | `https://www.cloudflare.com` | Cloudflare main URL. |
| `LARAVEL_CLOUDFLARE_IPV4_PATH` | `ips-v4` | Path of the IPv4 list. |
| `LARAVEL_CLOUDFLARE_IPV6_PATH` | `ips-v6` | Path of the IPv6 list. |
| `LARAVEL_CLOUDFLARE_TIMEOUT` | `10` | Request timeout in seconds. |
| `LARAVEL_CLOUDFLARE_CONNECT_TIMEOUT` | `5` | Connect timeout in seconds. |
| `LARAVEL_CLOUDFLARE_SCHEDULE` | `false` | Register `cloudflare:reload` daily in the scheduler. |

To change one field in code, use `config.section_mut::<CloudflareConfig>()` in `with_config`.

## Real client IP

Set `LARAVEL_CLOUDFLARE_REPLACE_IP=true`. The global middleware `cloudflare_client_ip` then:

1. compares the TCP peer with Cloudflare's ranges (from the cache, loaded and cached on a miss) plus your own proxies;
2. for a Cloudflare peer, makes `request.ip()` return the `CF-Connecting-IP` address;
3. for any other peer, **removes** the `CF-Connecting-IP` header, so a visitor cannot forge it. The PHP package
   believes the header from any peer when `replace_ip` is on; this port does not.

Without `replace_ip`, append the middleware yourself and read the address from the request:

```rust
use laravel_cloudflare::CloudflareRequest;
use laravel_cloudflare::integration::cloudflare_client_ip;

.with_middleware(|middleware, _| {
    middleware.append(cloudflare_client_ip);
})

// in a handler
let ip = request.real_ip();          // Cloudflare address, or request.ip()
let behind = request.behind_cloudflare();
```

### Kernel trusted proxies

Laravel Rust applies trusted proxies once, before any middleware, so `X-Forwarded-For` and `X-Forwarded-Proto` from
Cloudflare are believed. Set `LARAVEL_CLOUDFLARE_TRUST_PROXIES=true`, or call the helper yourself:

```rust
use laravel_cloudflare::{Ranges, trust_cloudflare_proxies};

.with_middleware(|middleware, _| {
    let mut ranges = Ranges::bundled();
    ranges.extend(&Ranges::parse(["10.0.0.0/8"]).expect("valid proxies"));
    trust_cloudflare_proxies(middleware, &ranges).expect("valid ranges");
})
```

This is synchronous, so it uses the snapshot bundled with the crate (not the cache). When Cloudflare adds a range
and you have not updated the crate yet, its traffic simply shows Cloudflare's address; use the middleware above for
a list that follows `cloudflare:reload`. If the kernel trusts Cloudflare, it derives `request.ip()` from
`X-Forwarded-For` and that value wins over the replaced address; both are the visitor for real Cloudflare traffic.

## Refreshing the cache

```shell
laravel cloudflare:reload
laravel cloudflare:view
```

`cloudflare:reload` downloads both lists, refuses an answer that is not a list of networks, and stores it in the
cache. `cloudflare:view` prints the stored addresses. To run the reload daily set `LARAVEL_CLOUDFLARE_SCHEDULE=true`,
or schedule it yourself:

```rust
schedule.command("cloudflare:reload").daily();
```

If Cloudflare cannot be reached and nothing is cached, the middleware uses the bundled ranges for that request and
does not cache them.

## Custom proxies callback

The counterpart of `LaravelCloudflare::getProxiesUsing()`:

```rust
providers.add(CloudflareServiceProvider::default().get_proxies_using(|| async {
    Ok(vec!["173.245.48.0/20".to_owned()])
}));
```

## Without the framework

```rust
use laravel_cloudflare::{CloudflareProxies, IpVersion, Ranges, client_ip};

let proxies = CloudflareProxies::default_client()?;
let cloudflare: Ranges = proxies.load_ranges(IpVersion::Any).await?;

let real = client_ip(peer, headers.get("cf-connecting-ip"), &cloudflare);
```

## Coverage of monicahq/laravel-cloudflare

| PHP feature | Status |
| --- | --- |
| `CloudflareProxies::load` with `IP_VERSION_4/6/ANY` | done (`CloudflareProxies::load`, `IpVersion`) |
| Config: `enabled`, `replace_ip`, `cache`, `url`, `ipv4-path`, `ipv6-path` | done (`LARAVEL_CLOUDFLARE_*`) |
| `TrustProxies` middleware, Cloudflare ranges become trusted proxies | done (`cloudflare_client_ip`, `trust_cloudflare_proxies`, `LARAVEL_CLOUDFLARE_TRUST_PROXIES`) |
| `replace_ip` with `Cf-Connecting-Ip` | done, stricter: only from Cloudflare peers |
| `$alwaysTrustProxies` merge | done (`LARAVEL_CLOUDFLARE_PROXIES`) |
| Cache with `rememberForever` | done with a 30 day lifetime (the cache has no "forever") |
| `cloudflare:reload`, `cloudflare:view` | done |
| `LaravelCloudflare::getProxiesUsing` | done (`get_proxies_using`) |
| Scheduler suggestion | done, opt in (`LARAVEL_CLOUDFLARE_SCHEDULE`) |
| `CloudflareProxies` facade | not applicable: use `Inject<CloudflareService>` |
| `vendor:publish` of the config file | not applicable: configuration is read from the environment |
| Kernel trusted proxies from the live cache | not done: the framework applies them synchronously at build time |

Estimated coverage: about 90 percent of the PHP package's features, including its Laravel integration.

## Feature flags

| Feature | Default | Enables |
| --- | --- | --- |
| `laravel` | yes | `CloudflareConfig`, `CloudflareServiceProvider`, `CloudflareService`, the middleware, the commands. Depends on `laravel-rust` with default features off. |

With `--no-default-features` you get `CloudflareProxies`, `Ranges`, `client_ip` and the error type. The HTTP stack
(`reqwest` 0.13 with rustls and the `ring` provider) matches `laravel-rust`, so applications compile one copy.

## Testing

```shell
cargo test
cargo test --no-default-features
```

Tests use a local mock server and never call Cloudflare. In your own tests set `LARAVEL_CLOUDFLARE_ENABLED=false`.

## Sources

- IP ranges: <https://developers.cloudflare.com/fundamentals/concepts/cloudflare-ip-addresses/>
  (<https://www.cloudflare.com/ips-v4>, <https://www.cloudflare.com/ips-v6>)
- `CF-Connecting-IP`: <https://developers.cloudflare.com/fundamentals/reference/http-headers/#cf-connecting-ip>

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-cloudflare-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE). The feature set mirrors `monicahq/laravel-cloudflare` (MIT, Copyright (c) 2018 Ogün Karakuş,
2018 Alexis Saettler); its notice is in [NOTICE](NOTICE).
