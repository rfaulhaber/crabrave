//! Every builder and response a caller receives can be written in a signature.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::Crabrave;
use crabrave::handlers::following::{FollowingBuilder, FollowingResponse};
use crabrave::handlers::likes::{LikesBuilder, LikesResponse};

struct Builders {
    likes: [LikesBuilder; 2],
    following: [FollowingBuilder; 2],
}

fn liked_ids(response: &LikesResponse) -> Vec<&str> {
    response.liked_posts.iter().map(|p| p.id.as_str()).collect()
}

fn followed_names(response: &FollowingResponse) -> Vec<&str> {
    response.blogs.iter().map(|b| b.name.as_str()).collect()
}

#[test]
fn likes_and_following_types_are_nameable() {
    let crab = Crabrave::builder().consumer_key("key").build().unwrap();
    let builders = Builders {
        likes: [crab.users().likes(), crab.blogs("example").likes()],
        following: [crab.users().following(), crab.blogs("example").following()],
    };
    assert_eq!(builders.likes.len() + builders.following.len(), 4);

    let likes = serde_json::from_str(r#"{ "liked_posts": [] }"#).unwrap();
    assert!(liked_ids(&likes).is_empty());
    let following = serde_json::from_str(r#"{ "blogs": [], "total_blogs": 0 }"#).unwrap();
    assert!(followed_names(&following).is_empty());
}
