//! An edit replaces the whole post, so one made from a post sends all of it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::{Post, PostState};
use crabrave::handlers::posts::EditPostBuilder;
use crabrave::npf::ContentBlock;
use crabrave::{CrabError, Crabrave};
use serde_json::{Value, json};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Edits `post`, and returns the result and the requests that were sent.
async fn edit(
    post: Value,
    change: impl FnOnce(EditPostBuilder) -> EditPostBuilder,
) -> (Result<(), CrabError>, Vec<(String, Value)>) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "meta": { "status": 200, "msg": "OK" }, "response": { "id": "5" }
        })))
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();

    let post: Post = serde_json::from_value(post).unwrap();
    let builder = client.blogs("example").edit_from(&post);
    let result = change(builder).send().await.map(|_| ());
    let sent = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| {
            (
                format!("{} {}", r.method, r.url.path()),
                r.body_json().unwrap(),
            )
        })
        .collect();
    (result, sent)
}

fn post(extra: Value) -> Value {
    let mut post = json!({
        "id_string": "5", "blog_name": "example", "post_url": "https://example.com/5",
        "type": "blocks", "timestamp": 1, "reblog_key": "own-key", "state": "draft",
        "content": [{ "type": "text", "text": "a" }, { "type": "text", "text": "b" }],
        "layout": [{ "type": "rows", "display": [{ "blocks": [0, 1] }] }],
        "tags": ["old"], "slug": "a-slug", "interactability_reblog": "noone",
        "source_url": "https://source.example/"
    });
    post.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    post
}

#[tokio::test]
async fn a_change_keeps_the_rest_of_the_post() {
    let original = post(json!({}));
    let (result, sent) = edit(original.clone(), |b| b.tags(["new"])).await;
    result.unwrap();
    assert_eq!(
        sent,
        [(
            "PUT /blog/example/posts/5".to_string(),
            json!({
                "content": original["content"],
                "layout": original["layout"],
                "tags": "new",
                "state": "draft",
                "slug": "a-slug",
                "interactability_reblog": "noone",
                "source_url": "https://source.example/",
            })
        )]
    );
}

#[tokio::test]
async fn every_state_is_kept() {
    for (read, sent_state) in [
        ("published", "published"),
        ("queued", "queue"),
        ("draft", "draft"),
        ("private", "private"),
    ] {
        let (result, sent) = edit(post(json!({ "state": read })), |b| b).await;
        result.unwrap();
        assert_eq!(sent[0].1["state"], sent_state);
        assert_eq!(sent[0].1["tags"], "old");
    }
}

#[tokio::test]
async fn a_schedule_is_kept() {
    let scheduled = post(json!({
        "state": "queued", "queued_state": "scheduled", "publish_on": "2030-01-01T00:00:00Z"
    }));
    let (result, sent) = edit(scheduled, |b| b.tags(["new"])).await;
    result.unwrap();
    assert_eq!(sent[0].1["publish_on"], "2030-01-01T00:00:00Z");
}

#[tokio::test]
async fn a_reblog_keeps_its_parent() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/live/single_post.json")).unwrap();
    let original = fixture["response"].clone();
    let (result, sent) = edit(original.clone(), |b| b.tags(["new"])).await;
    result.unwrap();
    for key in ["parent_post_id", "parent_tumblelog_uuid", "reblog_key"] {
        assert!(original[key].is_string(), "{key} is not in the fixture");
        assert_eq!(sent[0].1[key], original[key]);
    }
    assert_eq!(sent[0].1["tags"], "new");
}

#[tokio::test]
async fn an_original_post_has_no_parent() {
    let (_, sent) = edit(post(json!({})), |b| b).await;
    assert_eq!(sent[0].1.get("reblog_key"), None);
}

#[tokio::test]
async fn new_content_drops_the_layout_of_the_old_content() {
    let one = || [ContentBlock::text("one block")];
    let (_, sent) = edit(post(json!({})), |b| b.content(one())).await;
    assert_eq!(sent[0].1.get("layout"), None);

    let layout: Vec<_> = serde_json::from_value(json!([
        { "type": "rows", "display": [{ "blocks": [0] }] }
    ]))
    .unwrap();
    let (_, sent) = edit(post(json!({})), |b| b.layout(layout).content(one())).await;
    assert_eq!(sent[0].1["layout"][0]["display"][0]["blocks"], json!([0]));
}

#[tokio::test]
async fn a_post_that_is_not_complete_is_rejected() {
    let drafts: Value =
        serde_json::from_str(include_str!("fixtures/live/blog_drafts.json")).unwrap();
    for (incomplete, reason) in [
        (drafts["response"]["posts"][0].clone(), "legacy"),
        (post(json!({ "state": null })), "state"),
        (
            post(json!({ "trail": [{ "content": [] }], "parent_post_id": "4" })),
            "parent",
        ),
        (
            post(json!({ "state": "queued", "queued_state": "scheduled" })),
            "publish_on",
        ),
    ] {
        let (result, sent) = edit(incomplete, |b| b.tags(["new"])).await;
        let Err(CrabError::InvalidParameter(message)) = result else {
            panic!("expected {reason} to be rejected, got {result:?}");
        };
        assert!(message.contains(reason), "{message}");
        assert!(sent.is_empty());
    }
}

#[tokio::test]
async fn the_state_can_be_changed() {
    let (_, sent) = edit(post(json!({})), |b| b.state(PostState::Published)).await;
    assert_eq!(sent[0].1["state"], "published");
}
