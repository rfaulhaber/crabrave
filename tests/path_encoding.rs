//! Caller-supplied values cannot change which route a request reaches.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::{CrabError, CrabResult, Crabrave};
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Runs a call and returns its outcome with the raw path requested, if any.
async fn requested<F, T>(call: impl FnOnce(Crabrave) -> F) -> (CrabResult<T>, Option<String>)
where
    F: Future<Output = CrabResult<T>>,
{
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "meta": { "status": 200, "msg": "OK" },
            "response": []
        })))
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();

    let result = call(client).await;
    let requests = server.received_requests().await.unwrap();
    (result, requests.first().map(|r| r.url.path().to_string()))
}

#[tokio::test]
async fn keycap_emoji_reaction_is_not_parsed_as_a_fragment() {
    let (result, path) = requested(|c| async move {
        c.communities("example")
            .remove_reaction("1", "#\u{fe0f}\u{20e3}")
            .await
    })
    .await;
    result.unwrap();
    assert_eq!(
        path.as_deref(),
        Some("/communities/example/posts/1/reactions/%23%EF%B8%8F%E2%83%A3")
    );
}

#[tokio::test]
async fn blog_url_stays_in_one_segment() {
    let (_, path) =
        requested(|c| async move { c.blogs("https://example.tumblr.com/").likes().send().await })
            .await;
    assert_eq!(
        path.as_deref(),
        Some("/blog/https:%2F%2Fexample.tumblr.com%2F/likes")
    );
}

#[tokio::test]
async fn blog_uuid_is_sent_unescaped() {
    let (_, path) = requested(|c| async move { c.blogs("t:abc-123").info().await }).await;
    assert_eq!(path.as_deref(), Some("/blog/t:abc-123/info"));
}

#[tokio::test]
async fn segments_that_would_change_the_route_send_nothing() {
    for segment in ["", ".", ".."] {
        let (result, path) =
            requested(|c| async move { c.communities("example").leave(segment).await }).await;
        assert!(matches!(result, Err(CrabError::InvalidParameter(_))));
        assert_eq!(path, None);

        let (result, path) =
            requested(|c| async move { c.users().remove_filtered_tag(segment).await }).await;
        assert!(matches!(result, Err(CrabError::InvalidParameter(_))));
        assert_eq!(path, None);
    }
}
