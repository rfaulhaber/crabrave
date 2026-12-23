//! What a login callback gives: the code, or the reason there is none.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crabrave::CrabError;
use crabrave::oauth::{OAuth2Config, OAuthScope, callback_code};

#[test]
fn the_code_is_returned_when_the_state_matches() {
    for callback in [
        "http://localhost:8080/callback?code=abc%2B1&state=xyz",
        "http://localhost:8080/callback?state=xyz&code=abc%2B1#_=_",
        "myapp://callback?code=abc%2B1&state=xyz",
        "/callback?code=abc%2B1&state=xyz",
    ] {
        assert_eq!(callback_code(callback, "xyz").unwrap(), "abc+1");
    }
}

#[test]
fn the_state_from_the_authorize_url_is_the_expected_one() {
    let config =
        OAuth2Config::new("key", "secret", "http://localhost/", [OAuthScope::Basic]).unwrap();
    let (authorize_url, state) = config.authorize_url();
    let query = authorize_url.split_once('?').unwrap().1;
    let callback = format!("http://localhost/?code=abc&{query}");
    assert_eq!(callback_code(&callback, &state).unwrap(), "abc");
}

#[test]
fn another_state_is_rejected() {
    for (callback, expected) in [
        ("/callback?code=abc&state=other", "xyz"),
        ("/callback?code=abc&state=XYZ", "xyz"),
        ("/callback?code=abc&state=", "xyz"),
        ("/callback?code=abc", "xyz"),
        ("/callback?code=abc&state=other&state=xyz", "xyz"),
        ("/callback?code=abc&state=", ""),
        ("/callback?code=abc", ""),
    ] {
        let error = callback_code(callback, expected).unwrap_err();
        assert!(
            matches!(error, CrabError::OAuthStateMismatch),
            "{callback}: {error:?}"
        );
    }
}

#[test]
fn a_declined_login_gives_its_reason() {
    let error = callback_code(
        "/callback?error=access_denied&error_description=The+user+said+no&state=xyz",
        "xyz",
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "OAuth error: access_denied: The user said no"
    );

    // Tumblr's documentation doesn't say that an error comes with the state.
    let error = callback_code("/callback?error=access_denied", "xyz").unwrap_err();
    let CrabError::OAuth {
        error, description, ..
    } = error
    else {
        panic!("expected an OAuth error, got {error:?}");
    };
    assert_eq!(error, "access_denied");
    assert_eq!(description, None);
}

#[test]
fn a_url_that_is_not_a_callback_is_rejected() {
    for url in ["http://localhost/callback", "", "/callback?state=xyz"] {
        let error = callback_code(url, "xyz").unwrap_err();
        assert!(
            matches!(error, CrabError::InvalidParameter(_)),
            "{url}: {error:?}"
        );
    }
    let error = callback_code("http://[", "xyz").unwrap_err();
    assert!(matches!(error, CrabError::Url(_)), "{error:?}");
}
