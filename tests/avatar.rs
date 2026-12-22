//! Avatar responses are judged by HTTP status before content type.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::AvatarResponse;
use crabrave::{CrabError, CrabResult, Crabrave};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn avatar_for(response: ResponseTemplate) -> CrabResult<AvatarResponse> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/blog/example/avatar"))
        .respond_with(response)
        .mount(&server)
        .await;
    Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap()
        .blogs("example")
        .avatar(None)
        .await
}

fn assert_api_error(result: CrabResult<AvatarResponse>, expected: u16, needle: &str) {
    match result {
        Err(CrabError::Api {
            status, message, ..
        }) => {
            assert_eq!(status, expected);
            assert!(message.contains(needle), "message: {message}");
        }
        other => panic!("expected an Api error, got {other:?}"),
    }
}

#[tokio::test]
async fn image_body_on_an_error_status_is_an_error() {
    let response = ResponseTemplate::new(404).set_body_raw(vec![0x89, 0x50], "image/png");
    assert_api_error(avatar_for(response).await, 404, "image/png");
}

#[tokio::test]
async fn html_error_page_keeps_its_status() {
    let response = ResponseTemplate::new(503).set_body_raw("<h1>Unavailable</h1>", "text/html");
    assert_api_error(avatar_for(response).await, 503, "Unavailable");
}

#[tokio::test]
async fn json_error_envelope_keeps_its_message() {
    let response = ResponseTemplate::new(404).set_body_json(serde_json::json!({
        "meta": { "status": 404, "msg": "Not Found" },
        "response": []
    }));
    assert_api_error(avatar_for(response).await, 404, "Not Found");
}

#[tokio::test]
async fn redirect_to_the_image_is_followed() {
    let server = MockServer::start().await;
    Mock::given(path("/blog/example/avatar"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{}/stored.png", server.uri())),
        )
        .mount(&server)
        .await;
    Mock::given(path("/stored.png"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(vec![1, 2, 3], "image/png"))
        .mount(&server)
        .await;

    let client = Crabrave::builder()
        .consumer_key("key")
        .base_url(server.uri())
        .build()
        .unwrap();
    match client.blogs("example").avatar(None).await {
        Ok(AvatarResponse::ImageData(bytes)) => assert_eq!(bytes, [1, 2, 3]),
        other => panic!("expected image data, got {other:?}"),
    }
}
