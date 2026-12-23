//! Creating, editing and reblogging take the same options.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::{NotificationType, PostState};
use crabrave::media::MediaSource;
use crabrave::npf::{ContentBlock, DisplayBlock, LayoutBlock, RowsLayout};
use crabrave::{CrabError, Crabrave};
use serde_json::{Value, json};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

async fn setup() -> (MockServer, Crabrave) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "meta": { "status": 200, "msg": "OK" },
            "response": { "id": "1", "notifications": [] }
        })))
        .mount(&server)
        .await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();
    (server, client)
}

async fn only_request(server: &MockServer) -> Request {
    let mut requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    requests.remove(0)
}

async fn only_body(server: &MockServer) -> Value {
    only_request(server).await.body_json().unwrap()
}

fn one_row() -> LayoutBlock {
    RowsLayout::new(vec![DisplayBlock::new(vec![0, 1])]).into()
}

/// Sets every option that the three builders share.
macro_rules! with_every_option {
    ($builder:expr) => {
        $builder
            .content([ContentBlock::text("a")])
            .add_block(ContentBlock::text("b"))
            .layout([one_row()])
            .tags(["rust", "art"])
            .state(PostState::Queue)
            .slug("a-slug")
            .publish_on("2030-01-01T00:00:00Z")
            .date("2020-01-01T00:00:00Z")
            .send()
            .await
            .unwrap()
    };
}

fn every_option() -> Value {
    json!({
        "content": [{ "type": "text", "text": "a" }, { "type": "text", "text": "b" }],
        "layout": [one_row()],
        "tags": "rust,art",
        "state": "queue",
        "slug": "a-slug",
        "publish_on": "2030-01-01T00:00:00Z",
        "date": "2020-01-01T00:00:00Z",
    })
}

#[tokio::test]
async fn a_new_post_sends_every_option() {
    let (server, client) = setup().await;
    with_every_option!(client.blogs("example").create_post());
    let request = only_request(&server).await;
    assert_eq!(request.method.as_str(), "POST");
    assert_eq!(request.url.path(), "/blog/example/posts");
    assert_eq!(request.body_json::<Value>().unwrap(), every_option());
}

#[tokio::test]
async fn an_edit_sends_every_option() {
    let (server, client) = setup().await;
    with_every_option!(client.blogs("example").post("5").replace());
    let request = only_request(&server).await;
    assert_eq!(request.method.as_str(), "PUT");
    assert_eq!(request.url.path(), "/blog/example/posts/5");
    assert_eq!(request.body_json::<Value>().unwrap(), every_option());
}

#[tokio::test]
async fn a_reblog_sends_every_option() {
    let (server, client) = setup().await;
    with_every_option!(client.blogs("example").reblog("t:parent", "123", "key"));
    let request = only_request(&server).await;
    assert_eq!(request.method.as_str(), "POST");
    assert_eq!(request.url.path(), "/blog/example/posts");
    let mut expected = every_option();
    expected["parent_tumblelog_uuid"] = json!("t:parent");
    expected["parent_post_id"] = json!("123");
    expected["reblog_key"] = json!("key");
    assert_eq!(request.body_json::<Value>().unwrap(), expected);
}

#[tokio::test]
async fn unset_options_are_not_sent() {
    let (server, client) = setup().await;
    let blog = client.blogs("example");
    blog.create_post().send().await.unwrap();
    blog.post("5").replace().send().await.unwrap();
    blog.reblog("t:parent", "123", "key").send().await.unwrap();

    let sent: Vec<Value> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.body_json().unwrap())
        .collect();
    assert_eq!(
        sent,
        [
            json!({ "content": [] }),
            json!({}),
            json!({
                "parent_tumblelog_uuid": "t:parent",
                "parent_post_id": "123",
                "reblog_key": "key",
            }),
        ]
    );
}

#[tokio::test]
async fn only_an_edit_sends_an_empty_tag_list() {
    let (server, client) = setup().await;
    let blog = client.blogs("example");
    let none: [&str; 0] = [];
    blog.post("5").replace().tags(none).send().await.unwrap();
    blog.create_post().tags(none).send().await.unwrap();
    blog.reblog("t:parent", "123", "key")
        .tags(none)
        .send()
        .await
        .unwrap();

    let sent = server.received_requests().await.unwrap();
    assert_eq!(sent[0].body_json::<Value>().unwrap(), json!({ "tags": "" }));
    for request in &sent[1..] {
        assert_eq!(request.body_json::<Value>().unwrap().get("tags"), None);
    }
}

#[tokio::test]
async fn a_reblog_uploads_images_and_audio() {
    let (server, client) = setup().await;
    client
        .blogs("example")
        .reblog("t:parent", "123", "key")
        .comment("listen")
        .add_image(MediaSource::from_bytes("a.png", b"PNGDATA".to_vec()))
        .add_audio(MediaSource::from_bytes("b.mp3", b"MP3DATA".to_vec()))
        .send()
        .await
        .unwrap();

    let request = only_request(&server).await;
    let content_type = request.headers["content-type"].to_str().unwrap();
    assert!(content_type.starts_with("multipart/form-data"));
    let form = String::from_utf8(request.body).unwrap();
    for part in [
        r#"name="json""#,
        r#""parent_post_id":"123""#,
        r#""identifier":"media_0""#,
        r#""identifier":"media_1""#,
        r#"name="media_0"; filename="a.png""#,
        r#"name="media_1"; filename="b.mp3""#,
        "PNGDATA",
        "MP3DATA",
    ] {
        assert!(form.contains(part), "{part} is missing from {form}");
    }
}

#[tokio::test]
async fn a_tag_with_a_comma_is_rejected() {
    let (server, client) = setup().await;
    let blog = client.blogs("example");
    let tags = ["fine", "salt, pepper"];
    let errors = [
        blog.create_post().tags(tags).send().await.unwrap_err(),
        blog.post("5")
            .replace()
            .tags(tags)
            .send()
            .await
            .unwrap_err(),
        blog.reblog("t:parent", "123", "key")
            .tags(tags)
            .send()
            .await
            .unwrap_err(),
        blog.bulk_block(["one,two"], false).await.unwrap_err(),
    ];
    for error in &errors[..3] {
        assert!(matches!(error, CrabError::InvalidParameter(m) if m.contains("salt, pepper")));
    }
    assert!(matches!(&errors[3], CrabError::InvalidParameter(m) if m.contains("one,two")));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn lists_can_come_from_any_iterator() {
    let (server, client) = setup().await;
    let owned = vec!["one".to_string(), "two".to_string()];
    client
        .blogs("example")
        .bulk_block(&owned, true)
        .await
        .unwrap();
    assert_eq!(
        only_body(&server).await["blocked_tumblelogs"],
        json!("one,two")
    );

    let (server, client) = setup().await;
    client
        .blogs("example")
        .create_post()
        .content(owned.iter().map(ContentBlock::text))
        .tags(owned.iter().filter(|tag| *tag != "one"))
        .send()
        .await
        .unwrap();
    let body = only_body(&server).await;
    assert_eq!(body["tags"], "two");
    assert_eq!(body["content"][1]["text"], "two");

    let (server, client) = setup().await;
    client
        .blogs("example")
        .notifications()
        .types([NotificationType::Like])
        .omit_post_ids([7u64, 8])
        .send()
        .await
        .unwrap();
    let request = only_request(&server).await;
    let query: Vec<_> = request.url.query_pairs().into_owned().collect();
    for (key, value) in [
        ("types[0]", "like"),
        ("omit_post_ids[0]", "7"),
        ("omit_post_ids[1]", "8"),
    ] {
        assert!(query.contains(&(key.to_string(), value.to_string())));
    }
}
