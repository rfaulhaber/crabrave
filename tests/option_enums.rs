//! Enums for values that Tumblr sends and accepts as text.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::{NoteType, NotificationType, Post, PostFilter, PostState, PostType};
use crabrave::handlers::communities::{CommunityPrivacy, JoinType, MemberRole};
use crabrave::npf::{
    ContentBlock, DisplayMode, DisplayModeType, FormatType, InlineFormat, TextBlock, TextSubtype,
};
use crabrave::{CrabError, Crabrave};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::fmt::{Debug, Display};
use wiremock::MockServer;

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

/// The query and body of each request sent so far.
async fn sent(server: &MockServer) -> Vec<(String, Value)> {
    let requests = server.received_requests().await.unwrap();
    requests
        .iter()
        .map(|request| {
            (
                request.url.query().unwrap_or_default().to_string(),
                request.body_json().unwrap_or_default(),
            )
        })
        .collect()
}

fn check<T>(values: &[(T, &str)], unknown: fn(String) -> T)
where
    T: Clone + Debug + Display + PartialEq + Serialize + DeserializeOwned,
    T: for<'a> From<&'a str>,
{
    let extra = (unknown("brand_new".to_string()), "brand_new");
    for (value, text) in values.iter().chain([&extra]) {
        assert_eq!(serde_json::from_value::<T>(json!(text)).unwrap(), *value);
        assert_eq!(serde_json::to_value(value).unwrap(), json!(text));
        assert_eq!(value.to_string(), *text);
        assert_eq!(T::from(*text), *value);
    }
    assert!(serde_json::from_value::<T>(json!(1)).is_err());
}

#[test]
fn values_are_read_and_written_as_tumblr_spells_them() {
    check(
        &[
            (PostState::Published, "published"),
            (PostState::Queue, "queue"),
            (PostState::Draft, "draft"),
            (PostState::Private, "private"),
            (PostState::Unapproved, "unapproved"),
        ],
        PostState::Unknown,
    );
    check(
        &[
            (PostType::Text, "text"),
            (PostType::Quote, "quote"),
            (PostType::Link, "link"),
            (PostType::Answer, "answer"),
            (PostType::Video, "video"),
            (PostType::Audio, "audio"),
            (PostType::Photo, "photo"),
            (PostType::Chat, "chat"),
            (PostType::Blocks, "blocks"),
        ],
        PostType::Unknown,
    );
    check(
        &[
            (NoteType::Like, "like"),
            (NoteType::Reblog, "reblog"),
            (NoteType::Reply, "reply"),
        ],
        NoteType::Unknown,
    );
    check(
        &[
            (NotificationType::Like, "like"),
            (NotificationType::Reblog, "reblog"),
            (NotificationType::ReblogNaked, "reblog_naked"),
            (NotificationType::MilestonePost, "milestone_post"),
            (NotificationType::ConversationalNote, "conversational_note"),
        ],
        NotificationType::Unknown,
    );
    check(
        &[
            (JoinType::Free, "free"),
            (JoinType::Invite, "invite"),
            (JoinType::Request, "request"),
        ],
        JoinType::Unknown,
    );
    check(
        &[
            (CommunityPrivacy::Public, "public"),
            (CommunityPrivacy::Private, "private"),
        ],
        CommunityPrivacy::Unknown,
    );
    check(
        &[
            (MemberRole::Member, "member"),
            (MemberRole::Moderator, "moderator"),
            (MemberRole::Admin, "admin"),
        ],
        MemberRole::Unknown,
    );
    check(
        &[
            (TextSubtype::Heading1, "heading1"),
            (TextSubtype::Heading2, "heading2"),
            (TextSubtype::Quirky, "quirky"),
            (TextSubtype::Quote, "quote"),
            (TextSubtype::Indented, "indented"),
            (TextSubtype::Chat, "chat"),
            (TextSubtype::OrderedListItem, "ordered-list-item"),
            (TextSubtype::UnorderedListItem, "unordered-list-item"),
        ],
        TextSubtype::Unknown,
    );
    check(
        &[
            (FormatType::Bold, "bold"),
            (FormatType::Italic, "italic"),
            (FormatType::Strikethrough, "strikethrough"),
            (FormatType::Small, "small"),
            (FormatType::Link, "link"),
            (FormatType::Mention, "mention"),
            (FormatType::Color, "color"),
        ],
        FormatType::Unknown,
    );
    check(
        &[
            (DisplayModeType::Weighted, "weighted"),
            (DisplayModeType::Carousel, "carousel"),
        ],
        DisplayModeType::Unknown,
    );
}

fn queued_post() -> Value {
    json!({
        "id_string": "1",
        "blog_name": "example",
        "post_url": "https://example.tumblr.com/post/1",
        "type": "blocks",
        "timestamp": 1782713987,
        "state": "queued",
    })
}

#[tokio::test]
async fn the_state_of_a_queued_post_can_be_sent_back() {
    let post: Post = serde_json::from_value(queued_post()).unwrap();
    assert_eq!(post.state, Some(PostState::Queue));
    assert_eq!(serde_json::to_value(&post).unwrap()["state"], "queued");

    let (server, crab) = server().await;
    let state = post.state.unwrap();
    let blog = crab.blogs("b");
    let _ = blog
        .post(&post.id)
        .replace()
        .state(state.clone())
        .send()
        .await;
    let _ = blog.create_post().state(state.clone()).send().await;
    let _ = blog.reblog("t:u", "1", "k").state(state).send().await;

    let sent = sent(&server).await;
    assert_eq!(sent.len(), 3);
    for (_, body) in sent {
        assert_eq!(body["state"], "queue");
    }
}

#[test]
fn a_post_without_a_state_stays_without_one() {
    let mut value = queued_post();
    value.as_object_mut().unwrap().remove("state");
    let post: Post = serde_json::from_value(value).unwrap();
    assert_eq!(post.state, None);
    let written = serde_json::to_value(&post).unwrap();
    assert!(!written.as_object().unwrap().contains_key("state"));
}

#[tokio::test]
async fn filters_are_sent_as_text() {
    let (server, crab) = server().await;
    let blog = crab.blogs("b");
    let _ = blog.posts().post_type(PostType::Photo).send().await;
    let _ = crab
        .users()
        .dashboard()
        .post_type(PostType::Answer)
        .send()
        .await;
    let _ = blog.queue().filter(PostFilter::Text).send().await;
    let _ = blog.drafts().filter(PostFilter::Raw).send().await;
    let _ = blog.submissions().filter(PostFilter::Text).send().await;
    let unknown = NotificationType::Unknown("brand_new".to_string());
    let _ = blog
        .notifications()
        .types(vec![NotificationType::MilestonePost, unknown])
        .send()
        .await;

    let queries: Vec<_> = sent(&server).await.into_iter().map(|(q, _)| q).collect();
    assert_eq!(
        queries,
        [
            "type=photo&npf=true",
            "type=answer&npf=true",
            "filter=text&npf=true",
            "filter=raw&npf=true",
            "filter=text&npf=true",
            "types%5B0%5D=milestone_post&types%5B1%5D=brand_new",
        ]
    );
}

#[tokio::test]
async fn community_privacy_is_read_as_text_and_sent_as_a_number() {
    let (server, crab) = server().await;
    let community = crab.communities("c");
    for privacy in [CommunityPrivacy::Public, CommunityPrivacy::Private] {
        let _ = community
            .edit()
            .privacy(privacy)
            .join_type(JoinType::Request)
            .send()
            .await;
    }
    let unknown = CommunityPrivacy::Unknown("secret".to_string());
    let rejected = community.edit().privacy(unknown).send().await;
    assert!(matches!(rejected, Err(CrabError::InvalidParameter(_))));

    let bodies: Vec<_> = sent(&server).await.into_iter().map(|(_, b)| b).collect();
    assert_eq!(
        bodies,
        [
            json!({ "privacy": 0, "join_type": "request" }),
            json!({ "privacy": 1, "join_type": "request" }),
        ]
    );
}

#[test]
fn blocks_take_typed_options() {
    let block: ContentBlock = TextBlock::new("Hi")
        .subtype(TextSubtype::Quote)
        .formatting(vec![InlineFormat::new(0..1, FormatType::Bold)])
        .into();
    assert_eq!(
        serde_json::to_value(block).unwrap(),
        json!({
            "type": "text",
            "text": "Hi",
            "subtype": "quote",
            "formatting": [{ "start": 0, "end": 1, "type": "bold" }],
        })
    );
    assert_eq!(
        serde_json::to_value(DisplayMode::new(DisplayModeType::Carousel)).unwrap(),
        json!({ "type": "carousel" })
    );
}
