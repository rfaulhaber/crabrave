//! Telling kinds of errors apart.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::oauth::{OAuth2Config, OAuthScope, parse_callback};
use crabrave::{CrabError, Crabrave};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

async fn failure(response: ResponseTemplate) -> CrabError {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(response)
        .mount(&server)
        .await;
    let crab = Crabrave::builder()
        .consumer_key("key")
        .base_url(server.uri())
        .build()
        .unwrap();
    crab.blogs("b").info().await.unwrap_err()
}

#[tokio::test]
async fn an_error_from_the_api_has_a_status() {
    let envelope = serde_json::json!({ "meta": { "status": 401, "msg": "Unauthorized" } });
    let unauthorized = failure(ResponseTemplate::new(401).set_body_json(envelope)).await;
    assert_eq!(unauthorized.status(), Some(401));

    let rate_limited = failure(ResponseTemplate::new(429)).await;
    assert!(matches!(rate_limited, CrabError::RateLimit { .. }));
    assert_eq!(rate_limited.status(), Some(429));
}

#[tokio::test]
async fn an_error_without_a_response_has_no_status() {
    let crab = Crabrave::builder()
        .consumer_key("key")
        .base_url("http://127.0.0.1:1")
        .build()
        .unwrap();
    let error = crab.blogs("b").info().await.unwrap_err();
    assert!(matches!(error, CrabError::Http(_)));
    assert_eq!(error.status(), None);
}

#[test]
fn bad_oauth_input_is_an_invalid_parameter() {
    let config = OAuth2Config::new("key", "secret", "not a url", vec![OAuthScope::Basic]);
    let Err(CrabError::InvalidParameter(message)) = config else {
        panic!("expected an invalid parameter");
    };
    assert!(message.contains("redirect URI"), "{message}");

    assert!(matches!(
        parse_callback("http://localhost/callback"),
        Err(CrabError::InvalidParameter(_))
    ));
}
