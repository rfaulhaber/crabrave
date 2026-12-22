//! Wire layout and validation of posts that upload media.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::posts::CreatePostBuilder;
use crabrave::media::MediaSource;
use crabrave::npf::ContentBlock;
use crabrave::{CrabError, CrabResult, Crabrave};
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn source(bytes: &str) -> MediaSource {
    MediaSource::from_bytes("a.png", bytes.as_bytes())
}

fn image_block(identifier: &str) -> ContentBlock {
    serde_json::from_value(json!({
        "type": "image",
        "media": [{ "type": "image/png", "identifier": identifier }]
    }))
    .unwrap()
}

/// Sends a post and returns its outcome with the raw body, if one was sent.
async fn send(
    build: impl FnOnce(CreatePostBuilder) -> CreatePostBuilder,
) -> (CrabResult<()>, Option<String>) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "meta": { "status": 201, "msg": "Created" },
            "response": { "id": "1" }
        })))
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();

    let result = build(client.blogs("example").create_post())
        .send()
        .await
        .map(drop);
    let requests = server.received_requests().await.unwrap();
    let body = requests
        .first()
        .map(|r| String::from_utf8(r.body.clone()).unwrap());
    (result, body)
}

async fn assert_rejected(
    build: impl FnOnce(CreatePostBuilder) -> CreatePostBuilder,
    problem: &str,
) {
    let (result, body) = send(build).await;
    match result {
        Err(CrabError::InvalidParameter(message)) => {
            assert!(message.contains(problem), "message: {message}");
        }
        other => panic!("expected InvalidParameter, got {other:?}"),
    }
    assert_eq!(body, None);
}

#[tokio::test]
async fn json_part_comes_first_and_declares_its_content_type() {
    let (result, body) = send(|b| b.add_image(source("first")).add_image(source("second"))).await;
    result.unwrap();
    let body = body.unwrap();
    let parts: Vec<&str> = body
        .split("Content-Disposition: form-data; ")
        .skip(1)
        .collect();

    assert_eq!(parts.len(), 3);
    assert!(
        parts[0].starts_with("name=\"json\"\r\nContent-Type: application/json\r\n\r\n{"),
        "part: {}",
        parts[0]
    );
    assert!(
        parts[1].starts_with("name=\"media_0\"; filename=\"a.png\"\r\nContent-Type: image/png")
    );
    assert!(parts[1].contains("first"));
    assert!(parts[2].starts_with("name=\"media_1\""));
    assert!(parts[2].contains("second"));
}

#[tokio::test]
async fn generated_identifiers_avoid_explicit_ones() {
    let (result, body) = send(|b| {
        b.media_source("media_0", source("explicit"))
            .add_block(image_block("media_0"))
            .add_image(source("generated"))
    })
    .await;
    result.unwrap();
    let body = body.unwrap();
    assert!(body.contains("explicit") && body.contains("generated"));
    assert!(body.contains("name=\"media_0\"") && body.contains("name=\"media_1\""));
}

#[tokio::test]
async fn duplicate_identifiers_are_rejected() {
    assert_rejected(
        |b| {
            b.add_image(source("generated"))
                .media_source("media_0", source("explicit"))
        },
        "more than one upload",
    )
    .await;
}

#[tokio::test]
async fn uploads_no_block_uses_are_rejected() {
    assert_rejected(
        |b| {
            b.add_image(source("orphan"))
                .content(vec![ContentBlock::text("replaced")])
        },
        "not used by any content block",
    )
    .await;
}

#[tokio::test]
async fn unusable_identifiers_are_rejected() {
    for (identifier, problem) in [
        ("json", "reserved"),
        ("my photo", "form field name"),
        ("caf\u{e9}", "form field name"),
        ("", "form field name"),
    ] {
        assert_rejected(
            |b| {
                b.add_block(image_block(identifier))
                    .media_source(identifier, source("x"))
            },
            problem,
        )
        .await;
    }
}
