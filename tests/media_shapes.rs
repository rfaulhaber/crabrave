//! The shapes that Tumblr's NPF specification gives for media and layouts.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::npf::{Attribution, ContentBlock, LayoutBlock, MediaObject};
use serde_json::{Value, json};

fn block(json: Value) -> ContentBlock {
    serde_json::from_value(json).unwrap()
}

fn assert_round_trips<T: serde::Serialize + serde::de::DeserializeOwned>(json: Value) {
    let value: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(value).unwrap(), json);
}

#[test]
fn all_ten_colors_are_kept_in_order() {
    let colors: serde_json::Map<String, Value> = (0..10)
        .map(|i| (format!("c{i}"), json!(format!("00000{i}"))))
        .collect();
    let media = json!({ "url": "https://example.com/a.jpg", "colors": colors });
    let ContentBlock::Image(image) =
        block(json!({ "type": "image", "media": [media], "colors": colors }))
    else {
        panic!("expected an image");
    };

    let expected: Vec<String> = (0..10).map(|i| format!("00000{i}")).collect();
    let of_block: Vec<String> = image.colors.unwrap().into_values().collect();
    let of_media: Vec<String> = image.media[0]
        .colors
        .clone()
        .unwrap()
        .into_values()
        .collect();
    assert_eq!(of_block, expected);
    assert_eq!(of_media, expected);
}

#[test]
fn an_empty_list_means_no_colors() {
    let ContentBlock::Image(image) = block(json!({
        "type": "image",
        "media": [{ "url": "https://example.com/a.jpg", "colors": [] }],
        "colors": []
    })) else {
        panic!("expected an image");
    };
    assert_eq!(image.colors, None);
    assert_eq!(image.media[0].colors, None);
}

#[test]
fn a_duration_is_in_whole_milliseconds() {
    for (sent, expected) in [
        (json!(61_000), Some(61_000)),
        (json!(61_000.7), Some(61_000)),
        (json!(null), None),
    ] {
        let ContentBlock::Video(video) = block(json!({ "type": "video", "duration": sent })) else {
            panic!("expected a video");
        };
        assert_eq!(video.duration, expected);
    }
    for wrong in [json!(-1), json!("long")] {
        let result: Result<ContentBlock, _> =
            serde_json::from_value(json!({ "type": "video", "duration": wrong }));
        assert!(result.is_err());
    }
    assert_round_trips::<ContentBlock>(json!({ "type": "video", "duration": 61_000 }));
}

#[test]
fn a_poster_can_be_one_image_or_a_list() {
    fn poster(block: ContentBlock) -> Option<Vec<MediaObject>> {
        match block {
            ContentBlock::Link(link) => link.poster,
            ContentBlock::Audio(audio) => audio.poster,
            ContentBlock::Video(video) => video.poster,
            other => panic!("unexpected block {other:?}"),
        }
    }

    let image = json!({ "url": "https://example.com/poster.jpg" });
    for kind in ["link", "audio", "video"] {
        for sent in [image.clone(), json!([image])] {
            let block = block(json!({ "type": kind, "url": "u", "poster": sent }));
            let poster = poster(block).unwrap();
            assert_eq!(poster.len(), 1, "{kind}");
            assert_eq!(poster[0].url, "https://example.com/poster.jpg");
        }
        assert!(poster(block(json!({ "type": kind, "url": "u", "poster": null }))).is_none());
        assert!(poster(block(json!({ "type": kind, "url": "u" }))).is_none());
    }
}

#[test]
fn a_gif_keeps_the_poster_of_each_size() {
    assert_round_trips::<ContentBlock>(json!({
        "type": "image",
        "media": [{
            "type": "image/gif",
            "url": "https://example.com/a.gif",
            "poster": { "type": "image/jpeg", "url": "https://example.com/a.jpg" }
        }]
    }));
}

#[test]
fn an_ask_names_the_blog_that_asked() {
    let ask = json!({
        "type": "ask",
        "blocks": [0, 1],
        "attribution": {
            "type": "blog",
            "url": "https://example.tumblr.com",
            "blog": { "uuid": "t:example", "name": "example" }
        }
    });
    let LayoutBlock::Ask(layout) = serde_json::from_value(ask.clone()).unwrap() else {
        panic!("expected an ask");
    };
    let Some(Attribution::Blog(blog)) = &layout.attribution else {
        panic!("expected a blog, got {:?}", layout.attribution);
    };
    assert_eq!(blog.blog.as_ref().unwrap().name.as_deref(), Some("example"));
    assert_round_trips::<LayoutBlock>(ask);
}

#[test]
fn an_anonymous_ask_has_no_attribution() {
    for ask in [
        json!({ "type": "ask", "blocks": [0] }),
        json!({ "type": "ask", "blocks": [0], "attribution": [] }),
    ] {
        let LayoutBlock::Ask(layout) = serde_json::from_value(ask).unwrap() else {
            panic!("expected an ask");
        };
        assert!(layout.attribution.is_none());
    }
}

#[test]
fn rows_can_be_plain_lists_of_blocks() {
    let layout: LayoutBlock =
        serde_json::from_value(json!({ "type": "rows", "rows": [[1, 0], [2]] })).unwrap();
    assert_eq!(
        serde_json::to_value(layout).unwrap(),
        json!({ "type": "rows", "display": [{ "blocks": [1, 0] }, { "blocks": [2] }] })
    );
}

#[test]
fn rows_without_any_rows_are_accepted() {
    let LayoutBlock::Rows(rows) =
        serde_json::from_value(json!({ "type": "rows", "truncate_after": 1 })).unwrap()
    else {
        panic!("expected rows");
    };
    assert!(rows.display.is_empty());
    assert_eq!(rows.truncate_after, Some(1));
}
