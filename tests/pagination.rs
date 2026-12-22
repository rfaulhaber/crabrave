//! Fetching the next page with the link from the previous response.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::{NoteMode, NotificationType};
use crabrave::handlers::communities::TimelineType;
use crabrave::models::{Link, Links};
use crabrave::{CrabError, Crabrave};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

async fn server() -> (MockServer, Crabrave) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let crab = Crabrave::builder()
        .consumer_key("key")
        .consumer_secret("secret")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();
    (server, crab)
}

/// The path and query of the only request sent since the last call.
async fn sent(server: &MockServer) -> (String, BTreeMap<String, String>) {
    let requests = server.received_requests().await.unwrap();
    server.reset().await;
    assert_eq!(requests.len(), 1);
    let url = &requests[0].url;
    let pairs: Vec<_> = url.query_pairs().into_owned().collect();
    let query: BTreeMap<_, _> = pairs.iter().cloned().collect();
    assert_eq!(pairs.len(), query.len(), "repeated parameter: {pairs:?}");
    (url.path().to_string(), query)
}

fn query(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn link(value: Value) -> Link {
    serde_json::from_value(value).unwrap()
}

fn fixture_link(fixture: &str) -> Link {
    let body: Value = serde_json::from_str(fixture).unwrap();
    let links: Links = serde_json::from_value(body["response"]["_links"].clone()).unwrap();
    links.next.unwrap()
}

#[tokio::test]
async fn posts_keep_their_filters_and_take_the_page_number() {
    let (server, crab) = server().await;
    let next = fixture_link(include_str!("fixtures/live/blog_posts_npf.json"));
    let page_number = next.query_params.as_ref().unwrap()["page_number"]
        .as_str()
        .unwrap()
        .to_string();

    let _ = crab
        .blogs("crabrave-demo")
        .posts()
        .limit(5)
        .tags(["a", "b"])
        .after(100)
        .offset(20)
        .next_page(&next)
        .send()
        .await;

    let (path, sent) = sent(&server).await;
    assert_eq!(path, "/blog/crabrave-demo/posts");
    assert_eq!(
        sent,
        query(&[
            ("limit", "5"),
            ("tag[0]", "a"),
            ("tag[1]", "b"),
            ("after", "100"),
            ("npf", "true"),
            ("tumblelog", "crabrave-demo"),
            ("page_number", &page_number),
        ])
    );
}

#[tokio::test]
async fn conversation_notes_keep_microsecond_precision() {
    let (server, crab) = server().await;
    let next = fixture_link(include_str!("fixtures/live/blog_notes_conversation.json"));

    let _ = crab
        .blogs("crabrave-demo")
        .notes("819597601864335360")
        .mode(NoteMode::Conversation)
        .before_timestamp(1)
        .next_page(&next)
        .send()
        .await;

    assert_eq!(
        sent(&server).await.1,
        query(&[
            ("id", "819597601864335360"),
            ("mode", "conversation"),
            ("before_timestamp", "1783494710230425"),
        ])
    );
}

#[tokio::test]
async fn live_links_work_with_the_builder_they_came_from() {
    let (server, crab) = server().await;

    let next = fixture_link(include_str!("fixtures/live/blog_notifications.json"));
    let _ = crab
        .blogs("b")
        .notifications()
        .types(vec![NotificationType::Like])
        .before(1)
        .next_page(&next)
        .send()
        .await;
    assert_eq!(
        sent(&server).await.1,
        query(&[("types[0]", "like"), ("before", "1764453552")])
    );

    let next = fixture_link(include_str!("fixtures/live/user_likes.json"));
    let _ = crab
        .users()
        .likes()
        .limit(3)
        .after(1)
        .next_page(&next)
        .send()
        .await;
    assert_eq!(
        sent(&server).await.1,
        query(&[("limit", "3"), ("npf", "true"), ("before", "1785435832")])
    );

    let next = fixture_link(include_str!("fixtures/live/user_following.json"));
    let _ = crab
        .users()
        .following()
        .offset(1)
        .next_page(&next)
        .send()
        .await;
    assert_eq!(sent(&server).await.1, query(&[("offset", "21")]));
}

#[tokio::test]
async fn community_links_pass_every_parameter() {
    let (server, crab) = server().await;

    let next = link(json!({
        "href": "/v2/communities/x/timeline?cursor=abc&rawurldecode=1",
        "query_params": { "cursor": "abc", "rawurldecode": "1" }
    }));
    let _ = crab
        .communities("x")
        .timeline()
        .timeline_type(TimelineType::Polls)
        .cursor("old")
        .next_page(&next)
        .send()
        .await;
    assert_eq!(
        sent(&server).await.1,
        query(&[
            ("type", "polls"),
            ("npf", "true"),
            ("cursor", "abc"),
            ("rawurldecode", "1"),
        ])
    );

    let next = link(json!({ "query_params": { "before": 1234 } }));
    let _ = crab
        .communities("x")
        .invitations()
        .next_page(&next)
        .send()
        .await;
    assert_eq!(sent(&server).await.1, query(&[("before", "1234")]));
}

#[tokio::test]
async fn every_other_list_takes_a_link() {
    let (server, crab) = server().await;
    let next = link(json!({ "query_params": { "cursor": "abc" } }));
    let blog = crab.blogs("b");

    macro_rules! check {
        ($($builder:expr => $path:literal),* $(,)?) => {$(
            let _ = $builder.next_page(&next).send().await;
            let (path, query) = sent(&server).await;
            assert_eq!(path, $path);
            assert_eq!(query.get("cursor").map(String::as_str), Some("abc"), "{}", $path);
        )*};
    }
    check! {
        blog.queue().offset(1) => "/blog/b/posts/queue",
        blog.drafts() => "/blog/b/posts/draft",
        blog.submissions() => "/blog/b/posts/submission",
        blog.pages() => "/blog/b/pages",
        blog.blocks() => "/blog/b/blocks",
        blog.followers() => "/blog/b/followers",
        blog.following() => "/blog/b/following",
        blog.likes() => "/blog/b/likes",
        crab.users().dashboard() => "/user/dashboard",
    }
}

#[tokio::test]
async fn the_href_is_used_when_there_are_no_query_params() {
    let (server, crab) = server().await;
    for next in [
        json!({ "href": "/v2/user/following?offset=21&note=a%20b#top" }),
        json!({ "href": "/v2/user/following?offset=21&note=a+b", "query_params": [] }),
    ] {
        let _ = crab.users().following().next_page(&link(next)).send().await;
        assert_eq!(
            sent(&server).await.1,
            query(&[("offset", "21"), ("note", "a b")])
        );
    }
}

#[tokio::test]
async fn a_link_without_parameters_is_rejected() {
    let (server, crab) = server().await;

    for next in [json!({}), json!({ "href": "/v2/user/following" })] {
        let result = crab.users().following().next_page(&link(next)).send().await;
        assert!(matches!(result, Err(CrabError::InvalidParameter(_))));
    }

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_api_key_in_the_link_is_not_repeated() {
    let (server, _) = server().await;
    let crab = Crabrave::builder()
        .consumer_key("key")
        .base_url(server.uri())
        .build()
        .unwrap();

    let next = link(json!({ "href": "/v2/blog/b/posts?api_key=key&page_number=2" }));
    let _ = crab.blogs("b").posts().next_page(&next).send().await;

    assert_eq!(
        sent(&server).await.1,
        query(&[("api_key", "key"), ("npf", "true"), ("page_number", "2")])
    );
}
