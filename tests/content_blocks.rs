//! Building NPF content and layouts from outside the crate, where
//! `#[non_exhaustive]` rules out struct literals.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::npf::{
    AppAttribution, AskLayout, Attribution, AttributionBlog, AttributionPost, AudioBlock,
    BlogAttribution, BlogReference, ContentBlock, DisplayBlock, DisplayMode, DisplayModeType,
    FormatType, ImageBlock, InlineFormat, LayoutBlock, LinkBlock, MediaObject, PaywallBlock,
    PaywallSubtype, PollAnswer, PollBlock, PostAttribution, RowsLayout, TextBlock, TextSubtype,
    VideoBlock,
};
use serde_json::{Value, json};

fn wire(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn block(block: impl Into<ContentBlock>) -> Value {
    wire(block.into())
}

#[test]
fn text_blocks() {
    let text = TextBlock::new("a list item by staff")
        .subtype(TextSubtype::UnorderedListItem)
        .indent_level(1)
        .formatting(vec![
            InlineFormat::new(0..1, FormatType::Bold),
            InlineFormat::link(2..6, "https://example.com"),
            InlineFormat::color(7..11, "#ff492f"),
            InlineFormat::mention(15..20, BlogReference::new("t:abc")),
        ]);

    assert_eq!(
        block(text),
        json!({
            "type": "text",
            "text": "a list item by staff",
            "subtype": "unordered-list-item",
            "indent_level": 1,
            "formatting": [
                { "start": 0, "end": 1, "type": "bold" },
                { "start": 2, "end": 6, "type": "link", "url": "https://example.com" },
                { "start": 7, "end": 11, "type": "color", "hex": "#ff492f" },
                { "start": 15, "end": 20, "type": "mention", "blog": { "uuid": "t:abc" } }
            ]
        })
    );
}

#[test]
fn image_blocks() {
    let mut blog = AttributionBlog::default();
    blog.uuid = Some("t:abc".to_string());
    let image = ImageBlock::new(
        MediaObject::new("https://example.com/a.jpg")
            .media_type("image/jpeg")
            .dimensions(640, 480),
    )
    .alt_text("A cat")
    .caption("Asleep")
    .attribution(
        PostAttribution::new("https://example.com/post")
            .post(AttributionPost::new("123"))
            .blog(blog),
    );

    assert_eq!(
        block(image),
        json!({
            "type": "image",
            "media": [{
                "url": "https://example.com/a.jpg",
                "type": "image/jpeg",
                "width": 640,
                "height": 480
            }],
            "alt_text": "A cat",
            "caption": "Asleep",
            "attribution": {
                "type": "post",
                "url": "https://example.com/post",
                "post": { "id": "123" },
                "blog": { "uuid": "t:abc" }
            }
        })
    );
}

#[test]
fn uploads_refer_to_their_identifier() {
    let upload = || MediaObject::upload("cat");
    let media = json!({ "url": "", "identifier": "cat" });

    assert_eq!(
        block(ImageBlock::new(upload())),
        json!({ "type": "image", "media": [media] })
    );
    assert_eq!(
        block(VideoBlock::native(upload())),
        json!({ "type": "video", "provider": "tumblr", "media": media })
    );
    assert_eq!(
        block(AudioBlock::native(upload()).title("Purr").artist("Cat")),
        json!({
            "type": "audio",
            "provider": "tumblr",
            "media": media,
            "title": "Purr",
            "artist": "Cat"
        })
    );
}

#[test]
fn external_media_and_links() {
    assert_eq!(
        block(AudioBlock::external("https://example.com/song", "spotify").album("Album")),
        json!({
            "type": "audio",
            "url": "https://example.com/song",
            "provider": "spotify",
            "album": "Album"
        })
    );
    assert_eq!(
        block(
            VideoBlock::external("https://example.com/video", "youtube")
                .poster(vec![MediaObject::new("https://example.com/poster.jpg")])
        ),
        json!({
            "type": "video",
            "url": "https://example.com/video",
            "provider": "youtube",
            "poster": [{ "url": "https://example.com/poster.jpg" }]
        })
    );
    assert_eq!(
        block(
            LinkBlock::new("https://example.com")
                .title("Example")
                .description("A site")
        ),
        json!({
            "type": "link",
            "url": "https://example.com",
            "title": "Example",
            "description": "A site"
        })
    );
}

#[test]
fn paywalls_and_polls() {
    let mut paywall = PaywallBlock::new(PaywallSubtype::Divider);
    paywall.color = Some("#eeeeee".to_string());
    assert_eq!(
        block(paywall),
        json!({ "type": "paywall", "subtype": "divider", "color": "#eeeeee" })
    );

    assert_eq!(
        block(PollBlock::new(
            "poll-1",
            "Cats?",
            vec![
                PollAnswer::new("a1", "Yes"),
                PollAnswer::new("a2", "Also yes")
            ]
        )),
        json!({
            "type": "poll",
            "client_id": "poll-1",
            "question": "Cats?",
            "answers": [
                { "client_id": "a1", "answer_text": "Yes" },
                { "client_id": "a2", "answer_text": "Also yes" }
            ]
        })
    );
}

#[test]
fn layouts() {
    let rows: LayoutBlock = RowsLayout::new(vec![
        DisplayBlock::new(vec![0, 1]).mode(DisplayMode::new(DisplayModeType::Carousel)),
        DisplayBlock::new(vec![2]),
    ])
    .truncate_after(1)
    .into();
    assert_eq!(
        wire(rows),
        json!({
            "type": "rows",
            "display": [
                { "blocks": [0, 1], "mode": { "type": "carousel" } },
                { "blocks": [2] }
            ],
            "truncate_after": 1
        })
    );

    let ask: LayoutBlock = AskLayout::new(vec![0])
        .attribution(BlogAttribution::new(AttributionBlog::default()))
        .into();
    assert_eq!(
        wire(ask),
        json!({ "type": "ask", "blocks": [0], "attribution": { "type": "blog", "blog": {} } })
    );
}

#[test]
fn other_attributions() {
    let mut app = AppAttribution::new("https://example.com/app");
    app.app_name = Some("App".to_string());
    assert_eq!(
        wire(Attribution::from(app)),
        json!({ "type": "app", "url": "https://example.com/app", "app_name": "App" })
    );
    assert_eq!(
        wire(Attribution::from(BlogAttribution::new(
            AttributionBlog::default()
        ))),
        json!({ "type": "blog", "blog": {} })
    );
}

#[test]
fn fetched_blocks_can_be_changed_in_place() {
    let mut fetched: ContentBlock =
        serde_json::from_value(json!({ "type": "image", "media": [], "alt_text": "old" })).unwrap();

    let ContentBlock::Image(image) = &mut fetched else {
        panic!("expected an image, got {fetched:?}");
    };
    image.alt_text = Some("new".to_string());

    assert_eq!(wire(fetched)["alt_text"], "new");
}
