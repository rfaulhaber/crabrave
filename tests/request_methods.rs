//! Tests for the public request methods used to reach endpoints that have no
//! dedicated API.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::{CrabError, Crabrave, EmptyResponse};
use serde::Deserialize;
use serde_json::json;
use wiremock::matchers::{bearer_token, body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Debug, PartialEq, Deserialize)]
struct Widget {
    name: String,
}

fn client(server: &MockServer) -> Crabrave {
    Crabrave::builder()
        .consumer_key("test_key")
        .consumer_secret("test_secret")
        .access_token("test_token")
        .base_url(format!("{}/v2", server.uri()))
        .build()
        .unwrap()
}

fn widget_response() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "meta": { "status": 200, "msg": "OK" },
        "response": { "name": "sprocket" },
    }))
}

fn sprocket() -> Widget {
    Widget {
        name: "sprocket".to_string(),
    }
}

#[tokio::test]
async fn test_get_sends_auth_and_parameters_and_unwraps_the_envelope() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/new/widget"))
        .and(bearer_token("test_token"))
        .and(query_param("limit", "5"))
        .respond_with(widget_response())
        .expect(1)
        .mount(&server)
        .await;

    let widget: Widget = client(&server)
        .get("new/widget", Some(&[("limit", 5)]))
        .await
        .unwrap();

    assert_eq!(widget, sprocket());
}

#[tokio::test]
async fn test_get_without_parameters_sends_the_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/new/widget"))
        .and(query_param("api_key", "test_key"))
        .respond_with(widget_response())
        .expect(1)
        .mount(&server)
        .await;

    let crab = Crabrave::builder()
        .consumer_key("test_key")
        .base_url(server.uri())
        .build()
        .unwrap();
    let widget: Widget = crab.get("/new/widget", None::<&()>).await.unwrap();

    assert_eq!(widget, sprocket());
}

#[tokio::test]
async fn test_body_methods_send_json() {
    let server = MockServer::start().await;
    for verb in ["POST", "PUT", "PATCH", "DELETE"] {
        Mock::given(method(verb))
            .and(path("/v2/new/widget"))
            .and(bearer_token("test_token"))
            .and(body_json(json!({ "verb": verb })))
            .respond_with(widget_response())
            .expect(1)
            .mount(&server)
            .await;
    }

    let crab = client(&server);
    let route = "new/widget";
    let post: Widget = crab
        .post(route, Some(&json!({ "verb": "POST" })))
        .await
        .unwrap();
    let put: Widget = crab
        .put(route, Some(&json!({ "verb": "PUT" })))
        .await
        .unwrap();
    let patch: Widget = crab
        .patch(route, Some(&json!({ "verb": "PATCH" })))
        .await
        .unwrap();
    let delete: Widget = crab
        .delete(route, Some(&json!({ "verb": "DELETE" })))
        .await
        .unwrap();

    for widget in [post, put, patch, delete] {
        assert_eq!(widget, sprocket());
    }
}

#[tokio::test]
async fn test_no_body_is_sent_without_one() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/new/widget"))
        .and(query_param("id", "7"))
        .and(|req: &wiremock::Request| {
            req.body.is_empty() && !req.headers.contains_key("content-type")
        })
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let _: EmptyResponse = client(&server)
        .delete("new/widget?id=7", None::<&()>)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_pagination_href_can_be_used_as_a_route() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/user/following"))
        .and(query_param("offset", "21"))
        .respond_with(widget_response())
        .expect(1)
        .mount(&server)
        .await;

    let _: Widget = client(&server)
        .get("/v2/user/following?offset=21", None::<&()>)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_routes_naming_a_host_are_rejected() {
    let server = MockServer::start().await;
    let crab = client(&server);

    let same_host = format!("{}/v2/user/info", server.uri());
    for route in [
        same_host.as_str(),
        "https://example.com/steal",
        " https://example.com/steal",
        "HTTPS://example.com/steal",
        "//example.com/steal",
        r"\\example.com\steal",
        "https://[invalid",
    ] {
        let result: Result<Widget, _> = crab.get(route, None::<&()>).await;
        assert!(
            matches!(result, Err(CrabError::InvalidParameter(_))),
            "{route:?} gave {result:?}"
        );
    }

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn test_api_errors_and_rate_limits_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v2/missing"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "meta": { "status": 404, "msg": "Not Found" },
            "response": [],
        })))
        .mount(&server)
        .await;
    Mock::given(path("/v2/busy"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "30"))
        .mount(&server)
        .await;

    let crab = client(&server);
    let missing: Result<Widget, _> = crab.get("missing", None::<&()>).await;
    let busy: Result<Widget, _> = crab.post("busy", None::<&()>).await;

    assert!(matches!(missing, Err(CrabError::Api { status: 404, .. })));
    assert!(matches!(
        busy,
        Err(CrabError::RateLimit {
            retry_after: Some(30),
            ..
        })
    ));
}

#[tokio::test]
async fn test_request_futures_are_send() {
    fn assert_send<T: Send>(_: &T) {}
    let server = MockServer::start().await;
    let crab = client(&server);

    assert_send(&crab.get::<Widget, ()>("a", None));
    assert_send(&crab.post::<Widget, serde_json::Value>("a", None));
}
