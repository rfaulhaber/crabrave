//! Blocks fetched from the API are sent back unchanged when edited.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::npf::{ContentBlock, PaywallSubtype};
use serde_json::{Value, json};

fn round_trip(block: &Value) -> Value {
    let parsed: ContentBlock = serde_json::from_value(block.clone()).unwrap();
    serde_json::to_value(parsed).unwrap()
}

#[test]
fn image_exif_survives() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/live/blog_posts_npf.json")).unwrap();
    let images: Vec<&Value> = fixture["response"]["posts"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|post| post["content"].as_array().unwrap())
        .filter(|block| block.get("exif").is_some())
        .collect();
    assert_eq!(images.len(), 3);

    for image in images {
        assert_eq!(round_trip(image)["exif"], image["exif"]);
    }
}

#[test]
fn image_exif_accepts_numbers_and_empty_values() {
    let image = |exif: Value| json!({ "type": "image", "media": [], "exif": exif });
    assert_eq!(
        round_trip(&image(json!({ "ISO": 400 })))["exif"],
        json!({ "ISO": "400" })
    );
    assert_eq!(round_trip(&image(json!([]))).get("exif"), None);
}

#[test]
fn unknown_paywall_subtype_keeps_its_value() {
    let block = json!({ "type": "paywall", "subtype": "preview" });
    assert_eq!(round_trip(&block), block);

    let known: PaywallSubtype = serde_json::from_value(json!("divider")).unwrap();
    assert!(matches!(known, PaywallSubtype::Divider));
}
