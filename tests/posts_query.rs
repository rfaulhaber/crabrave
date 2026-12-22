//! Conflicting setters on the blog posts builder.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::PostsBuilder;
use crabrave::{CrabError, CrabResult, Crabrave};
use serde_json::json;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Sends the query and returns its outcome with every `tag` pair requested.
async fn send(
    build: impl FnOnce(PostsBuilder) -> PostsBuilder,
) -> (CrabResult<()>, Vec<(String, String)>) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "meta": { "status": 200, "msg": "OK" },
            "response": { "posts": [], "total_posts": 0 }
        })))
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();

    let result = build(client.blogs("example").posts())
        .send()
        .await
        .map(drop);
    let tags = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .flat_map(|r| r.url.query_pairs().into_owned().collect::<Vec<_>>())
        .filter(|(key, _)| key.starts_with("tag"))
        .collect();
    (result, tags)
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[tokio::test]
async fn the_last_tag_filter_wins() {
    let (result, tags) = send(|b| b.tag("a").tags(["b", "c"])).await;
    result.unwrap();
    assert_eq!(tags, pairs(&[("tag[0]", "b"), ("tag[1]", "c")]));

    let (result, tags) = send(|b| b.tags(["b", "c"]).tag("a")).await;
    result.unwrap();
    assert_eq!(tags, pairs(&[("tag", "a")]));
}

#[tokio::test]
async fn before_with_offset_is_rejected_without_a_request() {
    let (result, _) = send(|b| b.before(1).offset(20)).await;
    assert!(matches!(result, Err(CrabError::InvalidParameter(_))));
}

#[tokio::test]
async fn before_and_offset_work_alone() {
    send(|b| b.before(1)).await.0.unwrap();
    send(|b| b.offset(20)).await.0.unwrap();
}
