//! An avatar can be read as a URL or as an image.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::AvatarSize;
use crabrave::{CrabError, CrabResult, Crabrave};
use serde_json::{Value, json};
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

const AVATAR: &str = "/blog/example/avatar/128";

async fn server_with(response: ResponseTemplate) -> (MockServer, Crabrave) {
    let server = MockServer::start().await;
    Mock::given(path(AVATAR))
        .respond_with(response)
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .user_agent("avatar-test")
        .base_url(server.uri())
        .build()
        .unwrap();
    (server, client)
}

fn redirect(location: &str) -> ResponseTemplate {
    ResponseTemplate::new(302).insert_header("Location", location)
}

#[tokio::test]
async fn the_url_is_read_without_fetching_the_image() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/live/avatar_redirect.json")).unwrap();
    let location = fixture["headers"][1]["value"].as_str().unwrap();
    let (server, client) = server_with(redirect(location)).await;

    let url = client
        .blogs("example")
        .avatar_url(AvatarSize::Px128)
        .await
        .unwrap();
    assert_eq!(url, location);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].headers["authorization"], "Bearer token");
    assert_eq!(requests[0].headers["user-agent"], "avatar-test");
}

#[tokio::test]
async fn a_relative_url_is_completed() {
    let (server, client) = server_with(redirect("/stored.png")).await;
    let url = client.blogs("example").avatar_url(AvatarSize::Px128).await;
    assert_eq!(url.unwrap(), format!("{}/stored.png", server.uri()));
}

#[tokio::test]
async fn the_image_is_fetched_with_its_type() {
    let (server, client) = server_with(redirect("/stored.jpg")).await;
    Mock::given(path("/stored.jpg"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(vec![1, 2, 3], "image/jpeg; charset=binary"),
        )
        .mount(&server)
        .await;

    let avatar = client
        .blogs("example")
        .avatar(AvatarSize::Px128)
        .await
        .unwrap();
    assert_eq!(avatar.bytes, [1, 2, 3]);
    assert_eq!(avatar.content_type, "image/jpeg");
}

#[tokio::test]
async fn every_size_is_sent_in_the_path() {
    use AvatarSize::*;
    assert_eq!(AvatarSize::default(), Px64);
    for (size, pixels) in [
        (Px16, 16),
        (Px24, 24),
        (Px30, 30),
        (Px40, 40),
        (Px48, 48),
        (Px64, 64),
        (Px96, 96),
        (Px128, 128),
        (Px512, 512),
    ] {
        assert_eq!(size.pixels(), pixels);
        let (server, client) = server_with(ResponseTemplate::new(200)).await;
        let _ = client.blogs("example").avatar(size).await;
        let requests = server.received_requests().await.unwrap();
        assert_eq!(
            requests[0].url.path(),
            format!("/blog/example/avatar/{pixels}")
        );
    }
}

/// Asserts that both methods fail with `status` and a message with `needle`.
async fn assert_api_error(response: ResponseTemplate, status: u16, needle: &str) {
    let (_server, client) = server_with(response).await;
    let blog = client.blogs("example");
    let results: [CrabResult<()>; 2] = [
        blog.avatar(AvatarSize::Px128).await.map(|_| ()),
        blog.avatar_url(AvatarSize::Px128).await.map(|_| ()),
    ];
    for result in results {
        match result {
            Err(CrabError::Api {
                status: actual,
                message,
                ..
            }) => {
                assert_eq!(actual, status);
                assert!(message.contains(needle), "message: {message}");
            }
            other => panic!("expected an Api error, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn an_image_with_an_error_status_is_an_error() {
    let response = ResponseTemplate::new(404).set_body_raw(vec![0x89, 0x50], "image/png");
    assert_api_error(response, 404, "image/png").await;
}

#[tokio::test]
async fn an_html_error_page_keeps_its_status() {
    let response = ResponseTemplate::new(503).set_body_raw("<h1>Unavailable</h1>", "text/html");
    assert_api_error(response, 503, "Unavailable").await;
}

#[tokio::test]
async fn a_json_error_keeps_its_message() {
    let response = ResponseTemplate::new(404).set_body_json(json!({
        "meta": { "status": 404, "msg": "Not Found" },
        "response": []
    }));
    assert_api_error(response, 404, "Not Found").await;
}

#[tokio::test]
async fn a_rate_limit_is_reported() {
    let (_server, client) =
        server_with(ResponseTemplate::new(429).insert_header("Retry-After", "7")).await;
    let result = client.blogs("example").avatar_url(AvatarSize::Px128).await;
    assert!(matches!(
        result,
        Err(CrabError::RateLimit {
            retry_after: Some(7),
            ..
        })
    ));
}

#[tokio::test]
async fn an_answer_of_another_kind_is_an_error() {
    let (_server, client) =
        server_with(ResponseTemplate::new(200).set_body_raw("<p>hi</p>", "text/html")).await;
    let blog = client.blogs("example");
    let image = blog.avatar(AvatarSize::Px128).await;
    assert!(matches!(image, Err(CrabError::InvalidResponse(m)) if m.contains("text/html")));
    let url = blog.avatar_url(AvatarSize::Px128).await;
    assert!(matches!(url, Err(CrabError::InvalidResponse(_))));

    let (_server, client) = server_with(ResponseTemplate::new(302)).await;
    let url = client.blogs("example").avatar_url(AvatarSize::Px128).await;
    assert!(matches!(url, Err(CrabError::InvalidResponse(_))));
}
