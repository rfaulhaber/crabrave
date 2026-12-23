//! Removing a community member, with a reason, a note and a ban.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::communities::{RemovalReason, RemoveMemberBuilder};
use crabrave::{CrabError, Crabrave};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Removes a member, and returns the result and the bodies that were sent.
async fn remove(
    reason: RemovalReason,
    options: impl FnOnce(RemoveMemberBuilder) -> RemoveMemberBuilder,
) -> (Result<(), CrabError>, Vec<Value>) {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/communities/rust-community/members/bad-blog"))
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

    let community = client.communities("rust-community");
    let result = options(community.remove_member("bad-blog", reason))
        .send()
        .await;
    let requests = server.received_requests().await.unwrap();
    let bodies = requests.iter().map(|r| r.body_json().unwrap()).collect();
    (result, bodies)
}

#[tokio::test]
async fn every_reason_is_sent_and_can_have_a_note() {
    for (reason, sent) in [
        (RemovalReason::CommunityGuidelines, "community_guidelines"),
        (RemovalReason::OffTopic, "off_topic"),
        (RemovalReason::Spam, "spam"),
        (
            RemovalReason::InappropriateBehavior,
            "inappropriate_behavior",
        ),
        (RemovalReason::TumblrGuidelines, "tumblr_guidelines"),
        (RemovalReason::Other, "other"),
    ] {
        let (result, bodies) = remove(reason, |b| b.note("third warning")).await;
        result.unwrap();
        assert_eq!(bodies, [json!({ "reason": sent, "note": "third warning" })]);
    }
}

#[tokio::test]
async fn only_the_reason_is_sent_by_default() {
    let (result, bodies) = remove(RemovalReason::Spam, |b| b).await;
    result.unwrap();
    assert_eq!(bodies, [json!({ "reason": "spam" })]);
}

#[tokio::test]
async fn a_ban_can_have_a_note() {
    let (result, bodies) = remove(RemovalReason::Spam, |b| b.ban(true).note("bot")).await;
    result.unwrap();
    assert_eq!(
        bodies,
        [json!({ "reason": "spam", "note": "bot", "ban_user": true })]
    );
}

#[tokio::test]
async fn another_reason_needs_a_note() {
    for note in [None, Some(""), Some("  ")] {
        let (result, bodies) = remove(RemovalReason::Other, |b| match note {
            Some(note) => b.note(note),
            None => b,
        })
        .await;
        assert!(matches!(result, Err(CrabError::InvalidParameter(_))));
        assert!(bodies.is_empty(), "a request was sent for {note:?}");
    }
}
