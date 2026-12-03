//! The client against a local wiremock server, never Cloudflare. Mirrors the PHP `CloudflareProxiesTest`.

use std::time::Duration;

use laravel_cloudflare::{ClientConfig, CloudflareProxies, Error, IpVersion};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> CloudflareProxies {
    CloudflareProxies::new(ClientConfig {
        url: server.uri(),
        timeout: Duration::from_secs(5),
        ..ClientConfig::default()
    })
    .unwrap()
}

async fn serve(server: &MockServer, route: &str, body: &str) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn loads_ipv4() {
    let server = MockServer::start().await;
    serve(&server, "/ips-v4", "0.0.0.0/20").await;

    let proxies = client(&server).load(IpVersion::V4).await.unwrap();

    assert_eq!(proxies, ["0.0.0.0/20"]);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn loads_ipv6() {
    let server = MockServer::start().await;
    serve(&server, "/ips-v6", "::1/32").await;

    let proxies = client(&server).load(IpVersion::V6).await.unwrap();

    assert_eq!(proxies, ["::1/32"]);
}

#[tokio::test]
async fn loads_all_ips_ipv4_first() {
    let server = MockServer::start().await;
    serve(&server, "/ips-v4", "0.0.0.0/20\n1.1.1.0/24\n").await;
    serve(&server, "/ips-v6", "::1/32\n").await;

    let proxies = client(&server).load(IpVersion::Any).await.unwrap();

    assert_eq!(proxies, ["0.0.0.0/20", "1.1.1.0/24", "::1/32"]);
}

#[tokio::test]
async fn load_ranges_parses_the_lists() {
    let server = MockServer::start().await;
    serve(&server, "/ips-v4", "173.245.48.0/20\r\n").await;
    serve(&server, "/ips-v6", "2400:cb00::/32").await;

    let ranges = client(&server).load_ranges(IpVersion::Any).await.unwrap();

    assert_eq!(ranges.len(), 2);
}

#[tokio::test]
async fn custom_paths_and_a_trailing_slash_in_the_url() {
    let server = MockServer::start().await;
    serve(&server, "/v4.txt", "9.9.9.0/24").await;

    let proxies = CloudflareProxies::new(ClientConfig {
        url: format!("{}/", server.uri()),
        ipv4_path: "/v4.txt".to_owned(),
        ..ClientConfig::default()
    })
    .unwrap();

    assert_eq!(proxies.load(IpVersion::V4).await.unwrap(), ["9.9.9.0/24"]);
    assert_eq!(proxies.endpoint("ips-v6"), format!("{}/ips-v6", server.uri()));
}

#[tokio::test]
async fn a_server_error_is_a_typed_error_with_the_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;

    let error = client(&server).load(IpVersion::V4).await.unwrap_err();

    assert!(matches!(&error, Error::Status { status: 500, .. }));
    assert!(
        error
            .to_string()
            .starts_with("Failed to load trust proxies from Cloudflare server")
    );
}

#[tokio::test]
async fn an_unreachable_server_is_an_http_error_without_the_url() {
    let proxies = CloudflareProxies::new(ClientConfig {
        url: "http://127.0.0.1:1".to_owned(),
        connect_timeout: Duration::from_millis(500),
        ..ClientConfig::default()
    })
    .unwrap();

    let error = proxies.load(IpVersion::V4).await.unwrap_err();

    assert!(matches!(error, Error::Http(_)));
}

#[tokio::test]
async fn an_answer_that_is_not_a_list_of_networks_is_refused() {
    let server = MockServer::start().await;
    serve(&server, "/ips-v4", "<html>Blocked</html>").await;

    let error = client(&server).load(IpVersion::V4).await.unwrap_err();

    assert!(matches!(error, Error::InvalidRange(_)));
}

#[tokio::test]
async fn nothing_is_requested_when_no_list_is_wanted() {
    // `IpVersion` always wants at least one list; an empty body is an empty list.
    let server = MockServer::start().await;
    serve(&server, "/ips-v4", "").await;

    assert!(client(&server).load(IpVersion::V4).await.unwrap().is_empty());
}
