//! A reblog comment is kept alongside other content blocks.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::Crabrave;
use crabrave::npf::ContentBlock;
use serde_json::{Value, json};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Sends a reblog and returns the `content` array of its request body.
async fn sent_content(
    build: impl FnOnce(
        crabrave::handlers::posts::ReblogBuilder,
    ) -> crabrave::handlers::posts::ReblogBuilder,
) -> Value {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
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

    build(client.blogs("example").reblog("t:parent", "123", "key"))
        .send()
        .await
        .unwrap();
    let requests = server.received_requests().await.unwrap();
    let body: Value = requests[0].body_json().unwrap();
    body["content"].clone()
}

#[tokio::test]
async fn comment_after_a_block_is_kept() {
    let content = sent_content(|b| {
        b.add_block(ContentBlock::link("https://example.com"))
            .comment("look!")
    })
    .await;
    assert_eq!(
        content,
        json!([
            { "type": "link", "url": "https://example.com" },
            { "type": "text", "text": "look!" }
        ])
    );
}

#[tokio::test]
async fn comment_before_a_block_comes_first() {
    let content = sent_content(|b| {
        b.comment("look!")
            .add_block(ContentBlock::link("https://example.com"))
    })
    .await;
    assert_eq!(content[0]["text"], "look!");
    assert_eq!(content[1]["type"], "link");
}

#[tokio::test]
async fn comment_after_content_is_kept() {
    let content = sent_content(|b| b.content(vec![ContentBlock::text("a")]).comment("b")).await;
    assert_eq!(content[0]["text"], "a");
    assert_eq!(content[1]["text"], "b");
}
