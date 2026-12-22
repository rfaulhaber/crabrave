//! Responses can be serialized, stored and read back.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::blog::PostsResponse;
use crabrave::handlers::user::DashboardResponse;
use serde::{Serialize, de::DeserializeOwned};

fn assert_round_trips<T: Serialize + DeserializeOwned>(fixture: &str) {
    let envelope: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let parsed: T = serde_json::from_value(envelope["response"].clone()).unwrap();

    let stored = serde_json::to_value(&parsed).unwrap();
    let restored: T =
        serde_json::from_value(stored.clone()).expect("stored response should be readable");
    assert_eq!(serde_json::to_value(&restored).unwrap(), stored);
}

#[test]
fn posts_response_round_trips() {
    assert_round_trips::<PostsResponse>(include_str!("fixtures/live/blog_posts_npf.json"));
}

#[test]
fn dashboard_response_round_trips() {
    assert_round_trips::<DashboardResponse>(include_str!("fixtures/live/user_dashboard_npf.json"));
}
