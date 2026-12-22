//! Post IDs nested inside posts arrive as JSON strings from the live API but
//! as numbers in the NPF spec's examples; both must deserialize.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::Post;
use crabrave::npf::{Attribution, ContentBlock};
use serde_json::json;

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
    attribution.post.as_ref().unwrap().id.as_deref()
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
        .map(|item| item.post.as_ref().unwrap().id.as_deref())
        .collect();
    assert_eq!(ids, [Some("12345"), Some("820735101718626304"), None]);
}
