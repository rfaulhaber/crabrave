//! Post IDs nested inside posts arrive as JSON strings from the live API but
//! as numbers in the NPF spec's examples; both must deserialize. Methods that
//! take an ID accept one from a response as well as text and numbers.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::Post;
use crabrave::handlers::communities::Reaction;
use crabrave::npf::{Attribution, ContentBlock};
use crabrave::{Crabrave, PostId};
use serde_json::{Value, json};
use wiremock::MockServer;

fn post(content: serde_json::Value, trail: serde_json::Value) -> Post {
    serde_json::from_value(json!({
        "id_string": "1",
        "blog_name": "example",
        "post_url": "https://example.tumblr.com/post/1",
        "type": "blocks",
        "timestamp": 1782713987,
        "content": content,
        "trail": trail,
    }))
    .expect("post should deserialize")
}

fn attributed_image(attributed_post: serde_json::Value) -> serde_json::Value {
    json!([{
        "type": "image",
        "media": [{ "type": "image/gif", "url": "https://example.com/a.gif" }],
        "attribution": {
            "type": "post",
            "url": "https://example.com/post",
            "post": attributed_post
        }
    }])
}

fn attributed_id(post: &Post) -> Option<&str> {
    let ContentBlock::Image(image) = &post.content[0] else {
        panic!("expected an image, got {:?}", post.content[0]);
    };
    let Some(Attribution::Post(attribution)) = &image.attribution else {
        panic!("expected a post attribution, got {:?}", image.attribution);
    };
    attribution
        .post
        .as_ref()
        .unwrap()
        .id
        .as_ref()
        .map(PostId::as_str)
}

#[test]
fn attribution_post_id_accepts_numbers_strings_and_absence() {
    let numeric = post(attributed_image(json!({ "id": 1234567890 })), json!([]));
    assert_eq!(attributed_id(&numeric), Some("1234567890"));

    let string = post(attributed_image(json!({ "id": "1234567890" })), json!([]));
    assert_eq!(attributed_id(&string), Some("1234567890"));

    let absent = post(attributed_image(json!({})), json!([]));
    assert_eq!(attributed_id(&absent), None);
}

#[test]
fn trail_post_id_accepts_numbers_strings_and_absence() {
    let parsed = post(
        json!([]),
        json!([
            { "post": { "id": 12345 } },
            { "post": { "id": "820735101718626304" } },
            { "post": {} }
        ]),
    );
    let ids: Vec<_> = parsed
        .trail
        .iter()
        .map(|item| item.post.as_ref().unwrap().id.as_ref())
        .map(|id| id.map(PostId::as_str))
        .collect();
    assert_eq!(ids, [Some("12345"), Some("820735101718626304"), None]);
}

async fn server() -> (MockServer, Crabrave) {
    let server = MockServer::start().await;
    let crab = Crabrave::builder()
        .consumer_key("key")
        .consumer_secret("secret")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();
    (server, crab)
}

async fn bodies(server: &MockServer) -> Vec<Value> {
    let requests = server.received_requests().await.unwrap();
    requests.iter().map(|r| r.body_json().unwrap()).collect()
}

#[tokio::test]
async fn an_id_from_a_post_can_be_passed_to_every_method() {
    let (server, crab) = server().await;
    let post = post(json!([]), json!([]));
    let blog = crab.blogs("b");
    let community = crab.communities("c");

    let _ = crab.users().like(&post.id, "k").await;
    let _ = crab.users().unlike(&post.id, "k").await;
    let _ = blog.post(&post.id).delete().await;
    let _ = blog.reblog("t:uuid", &post.id, "k").send().await;
    let _ = blog.reorder_queue(&post.id, 0).await;
    let _ = blog.block_with_post_id(&post.id).await;
    let _ = blog.notes(&post.id).send().await;
    let _ = blog.drafts().before_id(&post.id).send().await;
    let _ = blog
        .notifications()
        .omit_post_ids(vec![&post.id])
        .send()
        .await;
    let _ = crab.users().dashboard().since_id(&post.id).send().await;
    let _ = community
        .add_reaction(&post.id, Reaction::slug(":heart:"))
        .await;
    let _ = community.remove_reaction(&post.id, "1").await;
    let _ = community.moderated_post(&post.id).await;
    let _ = community.moderate_post(&post.id).await;
    let _ = community.restore_post(post.id).await;

    assert_eq!(server.received_requests().await.unwrap().len(), 15);
}

#[tokio::test]
async fn likes_send_the_id_as_a_number() {
    let (server, crab) = server().await;

    let _ = crab.users().like("820735101718626304", "k").await;
    let _ = crab.users().unlike(820735101718626304, "k").await;
    let _ = crab.users().like("not-a-number", "k").await;

    assert_eq!(
        bodies(&server).await,
        [
            json!({ "id": 820735101718626304_u64, "reblog_key": "k" }),
            json!({ "id": 820735101718626304_u64, "reblog_key": "k" }),
            json!({ "id": "not-a-number", "reblog_key": "k" }),
        ]
    );
}

#[test]
fn a_post_id_is_read_from_strings_and_whole_numbers() {
    let read = |value: Value| serde_json::from_value::<PostId>(value);

    assert_eq!(
        read(json!("820735101718626304")).unwrap(),
        "820735101718626304"
    );
    assert_eq!(
        read(json!(820735101718626304_u64)).unwrap(),
        PostId::from(820735101718626304)
    );
    for invalid in [json!(1.5), json!(-1), json!(null), json!(true), json!({})] {
        assert!(read(invalid.clone()).is_err(), "{invalid}");
    }
}

#[test]
fn a_post_id_is_written_as_a_string() {
    assert_eq!(serde_json::to_value(PostId::from(12)).unwrap(), json!("12"));
    assert_eq!(PostId::from(12).to_string(), "12");
}

#[test]
fn reblog_ids_accept_numbers() {
    let mut value = serde_json::to_value(post(json!([]), json!([]))).unwrap();
    value["parent_post_id"] = json!(12);
    value["reblogged_root_id"] = json!("34");
    value["reblogged_from_id"] = json!(null);

    let post: Post = serde_json::from_value(value).unwrap();
    assert_eq!(post.parent_post_id.unwrap(), "12");
    assert_eq!(post.reblogged_root_id.unwrap(), "34");
    assert!(post.reblogged_from_id.is_none());
}
