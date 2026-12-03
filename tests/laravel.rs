//! The Laravel Rust integration: provider, config section, cache, commands, middleware and scheduler.
#![cfg(feature = "laravel")]

use std::time::Duration;

use laravel::Application;
use laravel::cache;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Request;
use laravel::routing::Router;
use laravel::testing::prelude::*;
use laravel_cloudflare::{CloudflareConfig, CloudflareRequest, CloudflareService, CloudflareServiceProvider, Ranges};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CACHE_KEY: &str = "cloudflare.proxies";

async fn cloudflare() -> MockServer {
    let server = MockServer::start().await;

    for (route, body) in [
        ("/ips-v4", "173.245.48.0/20\n103.21.244.0/22\n"),
        ("/ips-v6", "2400:cb00::/32\n"),
    ] {
        Mock::given(method("GET"))
            .and(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .mount(&server)
            .await;
    }

    server
}

fn configure(provider: CloudflareServiceProvider) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/ip", |request: Request| async move { request.ip().to_string() });
                route.get("/real", |request: Request| async move { request.real_ip().to_string() });
                route.get("/via", |request: Request| async move {
                    format!(
                        "{}|{}",
                        request.behind_cloudflare(),
                        request.header("cf-connecting-ip").unwrap_or("none")
                    )
                });
            });
        })
}

fn app(server: &MockServer, envs: &[(&str, &str)]) -> Application {
    configure(CloudflareServiceProvider::default())
        .with_env("LARAVEL_CLOUDFLARE_URL", server.uri())
        .with_envs(envs.iter().copied())
        .create()
}

#[laravel::test]
async fn the_config_section_has_the_php_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CloudflareServiceProvider::default());
        })
        .create();

    let settings = app.config().section::<CloudflareConfig>().clone();

    assert!(settings.enabled);
    assert!(!settings.replace_ip);
    assert!(!settings.trust_proxies);
    assert!(!settings.schedule);
    assert_eq!(settings.cache, CACHE_KEY);
    assert_eq!(settings.url, "https://www.cloudflare.com");
    assert_eq!(settings.ipv4_path, "ips-v4");
    assert_eq!(settings.ipv6_path, "ips-v6");
    assert!(settings.proxies.is_empty());
    assert_eq!(settings.client_config().timeout, Duration::from_secs(10));
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CloudflareServiceProvider::default());
        })
        .with_envs([
            ("LARAVEL_CLOUDFLARE_ENABLED", "false"),
            ("LARAVEL_CLOUDFLARE_REPLACE_IP", "true"),
            ("LARAVEL_CLOUDFLARE_CACHE", "my.key"),
            ("LARAVEL_CLOUDFLARE_URL", "https://mirror.example"),
            ("LARAVEL_CLOUDFLARE_PROXIES", "10.0.0.0/8,192.168.1.1"),
            ("LARAVEL_CLOUDFLARE_TIMEOUT", "3"),
        ])
        .create();

    let settings = app.config().section::<CloudflareConfig>().clone();

    assert!(!settings.enabled);
    assert!(settings.replace_ip);
    assert_eq!(settings.cache, "my.key");
    assert_eq!(settings.url, "https://mirror.example");
    assert_eq!(settings.proxies, ["10.0.0.0/8", "192.168.1.1"]);
    assert_eq!(settings.client_config().timeout, Duration::from_secs(3));
}

#[laravel::test]
async fn reload_stores_the_proxies_in_the_cache_and_view_lists_them() {
    let server = cloudflare().await;
    let app = app(&server, &[]);

    app.command("cloudflare:view").await.assert_successful();

    app.command("cloudflare:reload")
        .await
        .assert_successful()
        .assert_error_output_contains("Cloudflare's IP blocks have been reloaded.");

    app.scope(async || {
        let stored: Vec<String> = cache::get(CACHE_KEY).await.unwrap().unwrap();

        assert_eq!(stored, ["173.245.48.0/20", "103.21.244.0/22", "2400:cb00::/32"]);
    })
    .await;

    app.command("cloudflare:view")
        .await
        .assert_successful()
        .assert_output_contains("Address")
        .assert_output_contains("173.245.48.0/20")
        .assert_output_contains("2400:cb00::/32");
}

#[laravel::test]
async fn reload_does_nothing_when_disabled() {
    let server = cloudflare().await;
    let app = app(&server, &[("LARAVEL_CLOUDFLARE_ENABLED", "false")]);

    app.command("cloudflare:reload")
        .await
        .assert_successful()
        .assert_no_output();

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn reload_fails_with_a_message_when_cloudflare_is_down() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let app = app(&server, &[]);

    app.command("cloudflare:reload")
        .await
        .assert_failed()
        .assert_error_output_contains("Could not reload Cloudflare's IP blocks");
}

#[laravel::test]
async fn a_custom_loader_replaces_the_cloudflare_request() {
    let server = cloudflare().await;
    let app = configure(
        CloudflareServiceProvider::default().get_proxies_using(|| async { Ok(vec!["9.9.9.0/24".to_owned()]) }),
    )
    .with_env("LARAVEL_CLOUDFLARE_URL", server.uri())
    .create();

    app.command("cloudflare:reload").await.assert_successful();
    app.command("cloudflare:view")
        .await
        .assert_output_contains("9.9.9.0/24")
        .assert_output_missing("173.245.48.0/20");

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn a_loader_that_returns_garbage_is_not_cached() {
    let server = cloudflare().await;
    let app =
        configure(CloudflareServiceProvider::default().get_proxies_using(|| async { Ok(vec!["nope".to_owned()]) }))
            .with_env("LARAVEL_CLOUDFLARE_URL", server.uri())
            .create();

    app.command("cloudflare:reload").await.assert_failed();
    app.command("cloudflare:view")
        .await
        .assert_successful()
        .assert_output_missing("nope");
}

#[laravel::test]
async fn the_service_is_resolved_from_the_container() {
    let server = cloudflare().await;
    let app = app(&server, &[("LARAVEL_CLOUDFLARE_PROXIES", "10.0.0.0/8")]);

    let service = app.resolve::<CloudflareService>().await;

    assert!(service.enabled());
    assert_eq!(service.cache_key(), CACHE_KEY);

    app.scope(async || {
        let ranges = service.ranges().await;

        assert!(ranges.contains("173.245.48.1".parse().unwrap()));
        assert!(ranges.contains("10.9.9.9".parse().unwrap()));
        assert!(!ranges.contains("198.51.100.1".parse().unwrap()));
    })
    .await;
}

#[laravel::test]
async fn a_cache_miss_loads_and_caches_the_ranges() {
    let server = cloudflare().await;
    let app = app(&server, &[]);
    let service = app.resolve::<CloudflareService>().await;

    app.scope(async || {
        assert!(service.cached().await.unwrap().is_none());

        let _ = service.ranges().await;

        assert_eq!(service.cached().await.unwrap().map(|proxies| proxies.len()), Some(3));
    })
    .await;
}

#[laravel::test]
async fn the_bundled_ranges_are_the_fallback_when_cloudflare_is_unreachable() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let app = app(&server, &[]);
    let service = app.resolve::<CloudflareService>().await;

    app.scope(async || {
        let ranges = service.ranges().await;

        assert_eq!(*ranges, Ranges::bundled());
        // The fallback is never cached.
        assert!(service.cached().await.unwrap().is_none());
    })
    .await;
}

#[laravel::test]
async fn the_middleware_replaces_the_ip_for_a_cloudflare_peer() {
    let server = cloudflare().await;
    let app = app(&server, &[("LARAVEL_CLOUDFLARE_REPLACE_IP", "true")]);

    app.get("/ip")
        .with_ip([173, 245, 48, 10])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_ok()
        .assert_see("203.0.113.9");

    app.get("/via")
        .with_ip([173, 245, 48, 10])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_see("true|203.0.113.9");
}

#[laravel::test]
async fn a_forged_header_from_another_peer_is_ignored_and_removed() {
    let server = cloudflare().await;
    let app = app(&server, &[("LARAVEL_CLOUDFLARE_REPLACE_IP", "true")]);

    app.get("/ip")
        .with_ip([198, 51, 100, 7])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_see("198.51.100.7")
        .assert_dont_see("203.0.113.9");

    app.get("/via")
        .with_ip([198, 51, 100, 7])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_see("false|none");
}

#[laravel::test]
async fn a_cloudflare_peer_without_the_header_keeps_its_address() {
    let server = cloudflare().await;
    let app = app(&server, &[("LARAVEL_CLOUDFLARE_REPLACE_IP", "true")]);

    app.get("/ip")
        .with_ip([173, 245, 48, 10])
        .await
        .assert_see("173.245.48.10");
    app.get("/ip")
        .with_ip([173, 245, 48, 10])
        .header("cf-connecting-ip", "garbage")
        .await
        .assert_see("173.245.48.10");
}

#[laravel::test]
async fn a_proxy_of_your_own_in_front_of_the_app_is_trusted_too() {
    let server = cloudflare().await;
    let app = app(
        &server,
        &[
            ("LARAVEL_CLOUDFLARE_REPLACE_IP", "true"),
            ("LARAVEL_CLOUDFLARE_PROXIES", "10.0.0.0/8"),
        ],
    );

    app.get("/ip")
        .with_ip([10, 0, 0, 5])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_see("203.0.113.9");
}

#[laravel::test]
async fn without_replace_ip_the_middleware_is_not_registered() {
    let server = cloudflare().await;
    let app = app(&server, &[]);

    app.get("/ip")
        .with_ip([173, 245, 48, 10])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_see("173.245.48.10");

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn real_ip_falls_back_to_the_request_ip() {
    let server = cloudflare().await;
    let app = app(&server, &[]);

    app.get("/real")
        .with_ip([198, 51, 100, 7])
        .await
        .assert_see("198.51.100.7");
}

#[laravel::test]
async fn disabled_means_the_middleware_passes_everything_through() {
    let server = cloudflare().await;
    let app = app(
        &server,
        &[
            ("LARAVEL_CLOUDFLARE_REPLACE_IP", "true"),
            ("LARAVEL_CLOUDFLARE_ENABLED", "false"),
        ],
    );

    app.get("/ip")
        .with_ip([173, 245, 48, 10])
        .header("cf-connecting-ip", "203.0.113.9")
        .await
        .assert_see("173.245.48.10");
}

#[laravel::test]
async fn trust_proxies_makes_the_kernel_believe_x_forwarded_for_from_cloudflare() {
    let server = cloudflare().await;
    let app = app(&server, &[("LARAVEL_CLOUDFLARE_TRUST_PROXIES", "true")]);

    app.get("/ip")
        .with_ip([173, 245, 48, 10])
        .header("x-forwarded-for", "203.0.113.9")
        .await
        .assert_see("203.0.113.9");
    app.get("/ip")
        .with_ip([198, 51, 100, 7])
        .header("x-forwarded-for", "203.0.113.9")
        .await
        .assert_see("198.51.100.7");
}

#[laravel::test]
async fn the_scheduler_hook_registers_the_reload_command_daily() {
    let server = cloudflare().await;
    let scheduled = app(&server, &[("LARAVEL_CLOUDFLARE_SCHEDULE", "true")]);
    let unscheduled = app(&server, &[]);

    scheduled
        .command("schedule:list")
        .await
        .assert_successful()
        .assert_output_contains("cloudflare:reload");
    unscheduled
        .command("schedule:list")
        .await
        .assert_output_missing("cloudflare:reload");
}
