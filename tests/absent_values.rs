//! A value that Tumblr leaves out is `None`, not `false` or `0`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::{BlogPage, Note, Post, TrailItem};
use crabrave::models::Blog;
use serde_json::{Value, json};

fn blog_info() -> Value {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/live/blog_info.json")).unwrap();
    fixture["response"]["blog"].clone()
}

fn first_post(fixture: &str) -> Value {
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    fixture["response"]["posts"][0].clone()
}

/// Removes `keys`, and checks that reading and writing doesn't bring them back.
fn without<T: serde::de::DeserializeOwned + serde::Serialize>(mut json: Value, keys: &[&str]) -> T {
    for key in keys {
        json.as_object_mut().unwrap().remove(*key);
    }
    let value: T = serde_json::from_value(json).unwrap();
    let written = serde_json::to_value(&value).unwrap();
    for key in keys {
        assert_eq!(written.get(key), None, "{key} was made up");
    }
    value
}

#[test]
fn a_blog_read_without_a_login_does_not_claim_to_be_unfollowed() {
    let blog: Blog = without(blog_info(), &["followed", "is_blocked_from_primary"]);
    assert_eq!(blog.followed, None);
    assert_eq!(blog.is_blocked_from_primary, None);
    assert_eq!(blog.posts, Some(22));
}

#[test]
fn a_blog_inside_a_post_does_not_claim_to_be_empty() {
    let post: Post = serde_json::from_value(first_post(include_str!(
        "fixtures/live/blog_posts_npf.json"
    )))
    .unwrap();
    let blog = post.blog.unwrap();
    assert_eq!(blog.posts, None);
    assert_eq!(blog.total_posts, None);
    assert_eq!(blog.ask, None);
    assert_eq!(blog.share_likes, None);
    assert_eq!(blog.theme_id, None);
}

#[test]
fn values_that_are_sent_are_kept() {
    let blog: Blog = serde_json::from_value(blog_info()).unwrap();
    for (value, key) in [
        (blog.is_nsfw, "is_nsfw"),
        (blog.ask, "ask"),
        (blog.ask_anon, "ask_anon"),
        (blog.asks_allow_media, "asks_allow_media"),
        (blog.can_chat, "can_chat"),
        (blog.can_send_fan_mail, "can_send_fan_mail"),
        (blog.can_subscribe, "can_subscribe"),
        (blog.subscribed, "subscribed"),
        (blog.share_likes, "share_likes"),
        (blog.followed, "followed"),
    ] {
        assert!(value.is_some(), "{key} was dropped");
        assert_eq!(value, blog_info()[key].as_bool(), "{key}");
    }
}

#[test]
fn a_post_read_without_a_login_does_not_claim_to_be_unliked() {
    let json = first_post(include_str!("fixtures/live/blog_posts_npf.json"));
    let post: Post = without(
        json.clone(),
        &[
            "liked",
            "followed",
            "can_like",
            "can_reblog",
            "can_reply",
            "can_send_in_message",
            "can_mute",
            "can_ignite",
            "can_blaze",
            "display_avatar",
            "muted",
            "mute_end_timestamp",
            "scheduled_publish_time",
        ],
    );
    assert_eq!(post.liked, None);
    assert_eq!(post.followed, None);
    assert_eq!(post.muted, None);
    assert_eq!(post.scheduled_publish_time, None);

    let post: Post = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(post.liked, json["liked"].as_bool());
    assert_eq!(post.muted, json["muted"].as_bool());
    assert!(post.liked.is_some() && post.muted.is_some());
}

#[test]
fn a_trail_item_knows_the_root_only_when_told() {
    let root: TrailItem =
        serde_json::from_value(json!({ "content": [], "is_root_item": true })).unwrap();
    assert_eq!(root.is_root_item, Some(true));

    let item: TrailItem = without(json!({ "content": [] }), &["is_root_item"]);
    assert_eq!(item.is_root_item, None);
}

#[test]
fn notes_and_pages_leave_out_what_is_missing() {
    let note: Note = without(
        json!({ "type": "like", "timestamp": 1, "blog_name": "a", "followed": true }),
        &["followed", "can_block"],
    );
    assert_eq!(note.followed, None);
    assert_eq!(note.can_block, None);

    let page: BlogPage = without(
        json!({ "title": "t", "body": "b", "url": "https://a.example/t" }),
        &["updated"],
    );
    assert_eq!(page.updated, None);
}
