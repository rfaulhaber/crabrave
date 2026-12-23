//! Only roles the API accepts can be assigned.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::handlers::communities::MemberRole;
use crabrave::{CrabError, Crabrave};
use wiremock::MockServer;

#[tokio::test]
async fn assigning_an_unknown_role_is_rejected_without_a_request() {
    let server = MockServer::start().await;
    let client = Crabrave::builder()
        .consumer_key("key")
        .access_token("token")
        .base_url(server.uri())
        .build()
        .unwrap();

    let result = client
        .communities("example")
        .change_role("some-blog", MemberRole::Unknown("owner".to_string()))
        .await;

    assert!(matches!(result, Err(CrabError::InvalidParameter(_))));
    assert!(server.received_requests().await.unwrap().is_empty());
}
