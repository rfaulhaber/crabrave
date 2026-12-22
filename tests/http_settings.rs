//! Tests for the HTTP settings on `Crabrave` and `OAuth2Config`, and for how
//! transport failures are reported.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::oauth::{OAuth2Config, OAuthScope};
use crabrave::{CrabError, Crabrave};
use std::time::Duration;
use wiremock::matchers::{header, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Nothing listens on port 1, so connections to it are refused.
const REFUSED: &str = "http://127.0.0.1:1";

async fn slow_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(30)))
        .mount(&server)
        .await;
    server
}

fn oauth_config() -> OAuth2Config {
    OAuth2Config::new(
        "key",
        "secret",
        "http://localhost/callback",
        vec![OAuthScope::Basic],
    )
    .unwrap()
}

#[tokio::test]
async fn test_timeouts_are_reported_as_timeouts() {
    let server = slow_server().await;
    let builder = || {
        Crabrave::builder()
            .consumer_key("key")
            .base_url(server.uri())
    };
    let limit = Duration::from_millis(100);

    for crab in [
        builder().timeout(limit).build().unwrap(),
        builder().read_timeout(limit).build().unwrap(),
    ] {
        let error = crab.blogs("staff").info().await.unwrap_err();
        assert!(matches!(error, CrabError::Http(_)), "{error:?}");
        assert!(error.is_timeout(), "{error:?}");
    }
}

#[tokio::test]
async fn test_connection_failure_is_not_a_timeout() {
    let crab = Crabrave::builder()
        .consumer_key("key")
        .base_url(REFUSED)
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap();

    let error = crab.blogs("staff").info().await.unwrap_err();

    assert!(matches!(error, CrabError::Http(_)), "{error:?}");
    assert!(!error.is_timeout());
    assert!(std::error::Error::source(&error).is_some());
}

#[tokio::test]
async fn test_http_errors_do_not_contain_the_api_key() {
    let crab = Crabrave::builder()
        .consumer_key("very_private_key")
        .base_url(REFUSED)
        .build()
        .unwrap();

    let error = crab.blogs("staff").info().await.unwrap_err();

    assert!(error.to_string().contains("/blog/staff"), "{error}");
    assert!(!format!("{error} {error:?}").contains("very_private_key"));
}

#[tokio::test]
async fn test_client_uses_the_proxy() {
    let proxy = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("host", "tumblr.invalid"))
        .respond_with(ResponseTemplate::new(418).set_body_string("from the proxy"))
        .expect(1)
        .mount(&proxy)
        .await;

    let crab = Crabrave::builder()
        .consumer_key("key")
        .base_url("http://tumblr.invalid")
        .proxy(proxy.uri())
        .build()
        .unwrap();
    let error = crab.blogs("staff").info().await.unwrap_err();

    assert!(
        matches!(error, CrabError::Api { status: 418, .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn test_token_exchange_uses_the_proxy() {
    let proxy = MockServer::start().await;
    Mock::given(method("CONNECT"))
        .respond_with(ResponseTemplate::new(502))
        .mount(&proxy)
        .await;

    let result = oauth_config()
        .with_proxy(proxy.uri())
        .with_timeout(Duration::from_secs(10))
        .exchange_code("code")
        .await;

    assert!(matches!(result, Err(CrabError::Http(_))), "{result:?}");
    let requests = proxy.received_requests().await.unwrap();
    assert!(
        requests.iter().any(|r| r.method.as_str() == "CONNECT"),
        "{requests:?}"
    );
}

#[tokio::test]
async fn test_invalid_settings_are_rejected() {
    let builder = || Crabrave::builder().consumer_key("key");

    assert!(matches!(
        builder().proxy("http://[invalid").build(),
        Err(CrabError::HttpClient(_))
    ));
    assert!(matches!(
        oauth_config()
            .with_user_agent("bad\nagent")
            .exchange_code("code")
            .await,
        Err(CrabError::InvalidUserAgent)
    ));
}

#[test]
fn test_authorize_url_returns_the_state_it_sent() {
    let (url, state): (String, String) = oauth_config().authorize_url();

    let sent = crabrave::oauth::parse_callback(&url).unwrap();
    assert_eq!(sent.get("state"), Some(&state));
}

#[cfg(feature = "cookies")]
#[tokio::test]
async fn test_cookies_are_sent() {
    let server = MockServer::start().await;
    let crab = Crabrave::builder()
        .consumer_key("key")
        .base_url(server.uri())
        .add_cookie("session_id=abc123", server.uri())
        .add_cookie("pfp=xyz789", server.uri())
        .add_cookie("other=1", "https://example.com")
        .build()
        .unwrap();

    crab.blogs("staff").info().await.unwrap_err();

    let requests = server.received_requests().await.unwrap();
    let cookies = requests[0].headers.get("cookie").unwrap().to_str().unwrap();
    assert!(cookies.contains("session_id=abc123"), "{cookies}");
    assert!(cookies.contains("pfp=xyz789"), "{cookies}");
    assert!(!cookies.contains("other"), "{cookies}");
}

#[cfg(feature = "cookies")]
#[test]
fn test_invalid_cookie_url_is_rejected() {
    let result = Crabrave::builder()
        .consumer_key("key")
        .add_cookie("a=b", "not a url")
        .build();

    assert!(matches!(result, Err(CrabError::Url(_))));
}
