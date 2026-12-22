//! Envelopes that carry `meta` but no `response` key.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::{CrabError, Crabrave};
use serde_json::json;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn client_answering(status: u16, body: serde_json::Value) -> (Crabrave, MockServer) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();
    (client, server)
}

#[tokio::test]
async fn error_without_response_key_keeps_message_and_details() {
    let (client, _server) = client_answering(
        400,
        json!({
            "meta": { "status": 400, "msg": "Bad Request" },
            "errors": [{ "title": "Invalid blog", "code": 8001, "detail": "No such blog" }]
        }),
    )
    .await;

    match client.blogs("example").info().await {
        Err(CrabError::Api {
            status,
            message,
            errors,
            ..
        }) => {
            assert_eq!(status, 400);
            assert!(message.starts_with("Bad Request"), "message: {message}");
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].code, Some(8001));
            assert_eq!(errors[0].detail.as_deref(), Some("No such blog"));
        }
        other => panic!("expected an Api error, got {other:?}"),
    }
}

#[tokio::test]
async fn success_without_response_key_is_still_an_error_for_typed_data() {
    let (client, _server) =
        client_answering(200, json!({ "meta": { "status": 200, "msg": "OK" } })).await;

    assert!(matches!(
        client.blogs("example").info().await,
        Err(CrabError::Serialization(_))
    ));
}
