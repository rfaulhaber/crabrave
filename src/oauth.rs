//! OAuth2 authentication helpers
//!
//! This module provides utilities to complete the OAuth2 authorization flow
//! with Tumblr's API.

use crate::http::HttpSettings;
use crate::response::parse_response_bytes_with_status;
use crate::{CrabError, CrabResult, Crabrave, EmptyResponse, OAUTH_AUTHORIZE_URL, OAUTH_TOKEN_URL};
use oauth2::basic::{BasicClient, BasicErrorResponse};
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet, EndpointSet,
    HttpRequest, HttpResponse, RedirectUrl, RequestTokenError, Scope, TokenResponse, TokenUrl,
};
use std::time::Duration;

/// `BasicClient` after this module configures auth + token URLs (typestate alias).
type ConfiguredBasicClient =
    BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

/// An OAuth scope that this client will use.
/// See [Tumblr's documentation around OAuth authorization](https://www.tumblr.com/docs/en/api/v2#oauth2-authorization) for more information.
#[derive(Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OAuthScope {
    /// "basic" scope
    Basic,
    /// "write" scope
    Write,
    /// "offline_access" scope
    Offline,
}

/// OAuth2 configuration for Tumblr
pub struct OAuth2Config {
    client_id: String,
    client_secret: String,
    redirect_uri: oauth2::RedirectUrl,
    scopes: Vec<OAuthScope>,
    http: HttpSettings,
}

impl OAuth2Config {
    /// Creates a new OAuth2 configuration
    ///
    /// # Arguments
    ///
    /// * `client_id` - Your application's consumer key
    /// * `client_secret` - Your application's consumer secret
    /// * `redirect_uri` - The redirect URI registered with your app
    /// * `scopes` - OAuth scopes to use. See `OAuthScope` for possible values
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::InvalidParameter`] if the redirect URI is not a valid URL.
    ///
    /// # Example
    ///
    /// ```
    /// use crabrave::oauth::{OAuth2Config, OAuthScope};
    ///
    /// let config = OAuth2Config::new(
    ///     "your_consumer_key",
    ///     "your_consumer_secret",
    ///     "http://localhost:8080/callback",
    ///     vec![OAuthScope::Basic],
    /// )?;
    /// # Ok::<(), crabrave::CrabError>(())
    /// ```
    pub fn new<S: IntoIterator<Item = OAuthScope>>(
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
        redirect_uri: impl Into<String>,
        scopes: S,
    ) -> CrabResult<Self> {
        let redirect_uri = redirect_uri.into();
        // Validate redirect URI eagerly so callers get a clear error at construction time
        let redirect_uri = RedirectUrl::new(redirect_uri.clone())
            .map_err(|e| CrabError::InvalidParameter(format!("invalid redirect URI: {e}")))?;
        Ok(Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            redirect_uri,
            scopes: scopes.into_iter().collect(),
            http: HttpSettings::default(),
        })
    }

    /// Returns this OAuth config's redirect URI.
    pub fn redirect_uri(&self) -> &str {
        self.redirect_uri.url().as_str()
    }

    /// Sets a custom User-Agent header for token requests
    ///
    /// By default, crabrave's own User-Agent is used.
    #[must_use]
    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.http.user_agent = Some(user_agent.into());
        self
    }

    /// Limits how long a token request may take in total
    ///
    /// There is no limit by default.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.http.timeout = Some(timeout);
        self
    }

    /// Sends token requests through a proxy, given its URL
    ///
    /// By default, the system's proxy settings are used.
    #[must_use]
    pub fn with_proxy(mut self, url: impl Into<String>) -> Self {
        self.http.proxy = Some(url.into());
        self
    }

    fn http_client(&self) -> CrabResult<reqwest::Client> {
        self.http
            .client_builder()?
            .build()
            .map_err(CrabError::http_client)
    }

    /// Builds a fully configured `BasicClient` from this config.
    ///
    /// The hard-coded auth/token URLs are constants verified at compile time, so URL parsing
    /// failures here would indicate a bug in this crate, not user error.
    fn basic_client(&self) -> ConfiguredBasicClient {
        #[allow(clippy::expect_used)]
        let auth_url = AuthUrl::new(OAUTH_AUTHORIZE_URL.to_string())
            .expect("Authorize URL is invalid. Please report this as a bug to github.com/rfaulhaber/crabrave/issues along with the code that produced this issue.");
        #[allow(clippy::expect_used)]
        let token_url = TokenUrl::new(OAUTH_TOKEN_URL.to_string())
            .expect("Token URL is invalid. Please report this as a bug to github.com/rfaulhaber/crabrave/issues along with the code that produced this issue.");

        BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_client_secret(ClientSecret::new(self.client_secret.clone()))
            .set_auth_uri(auth_url)
            .set_token_uri(token_url)
            .set_redirect_uri(self.redirect_uri.clone())
    }

    /// Generates the authorization URL and CSRF token
    ///
    /// Direct the user to this URL to authorize your application.
    ///
    /// # Returns
    ///
    /// A tuple of (authorization_url, csrf_token). Store the CSRF token for
    /// this user and pass it to [`callback_code`] when they are redirected back.
    ///
    /// # Example
    ///
    /// ```
    /// use crabrave::oauth::{OAuth2Config, OAuthScope};
    ///
    /// let config = OAuth2Config::new("key", "secret", "http://localhost/callback", vec![OAuthScope::Basic])?;
    /// let (auth_url, csrf_token) = config.authorize_url();
    ///
    /// println!("Visit this URL to authorize: {}", auth_url);
    /// // Store `csrf_token` for when the user comes back.
    /// # let _ = csrf_token;
    /// # Ok::<(), crabrave::CrabError>(())
    /// ```
    pub fn authorize_url(&self) -> (String, String) {
        fn map_scope(scope: &OAuthScope) -> Scope {
            match scope {
                OAuthScope::Basic => Scope::new("basic".to_string()),
                OAuthScope::Write => Scope::new("write".to_string()),
                OAuthScope::Offline => Scope::new("offline_access".to_string()),
            }
        }

        let scopes: Vec<Scope> = self.scopes.iter().map(map_scope).collect();

        let (auth_url, csrf_token) = self
            .basic_client()
            .authorize_url(CsrfToken::new_random)
            .add_scopes(scopes)
            .url();

        (auth_url.to_string(), csrf_token.into_secret())
    }

    /// Exchanges an authorization code for an access token
    ///
    /// After the user authorizes your app, Tumblr redirects to your redirect_uri
    /// with a `code` parameter. Get it with [`callback_code`], which also checks
    /// that the login was started by your app, and use this method to exchange it
    /// for tokens.
    ///
    /// # Arguments
    ///
    /// * `code` - The authorization code from the callback
    ///
    /// # Returns
    ///
    /// An `OAuth2Token` containing the access token and optional refresh token.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use crabrave::oauth::{OAuth2Config, callback_code};
    ///
    /// # async fn example(config: OAuth2Config, callback_url: &str, csrf_token: &str) -> Result<(), crabrave::CrabError> {
    /// let code = callback_code(callback_url, csrf_token)?;
    /// let token = config.exchange_code(code).await?;
    ///
    /// println!("Access token: {}", token.access_token);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::OAuth`] if Tumblr rejects the code.
    pub async fn exchange_code(&self, code: impl Into<String>) -> CrabResult<OAuth2Token> {
        let http_client = self.http_client()?;
        let token_result = self
            .basic_client()
            .exchange_code(AuthorizationCode::new(code.into()))
            .request_async(&|request| send_token_request(http_client.clone(), request))
            .await
            .map_err(token_error)?;

        Ok(OAuth2Token {
            access_token: token_result.access_token().secret().clone(),
            refresh_token: token_result.refresh_token().map(|t| t.secret().clone()),
            expires_in: token_result.expires_in().map(|d| d.as_secs()),
        })
    }

    /// Exchanges a refresh token for a new access token
    ///
    /// If your access token expires, use this method with your refresh token
    /// to get a new access token without requiring user interaction.
    ///
    /// # Arguments
    ///
    /// * `refresh_token` - The refresh token from a previous token exchange
    ///
    /// # Example
    ///
    /// ```no_run
    /// use crabrave::oauth::{OAuth2Config, OAuthScope};
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let config = OAuth2Config::new("key", "secret", "http://localhost/callback", vec![OAuthScope::Basic])?;
    ///
    /// // Use the refresh token from a previous exchange:
    /// let refresh_token = "your_refresh_token";
    /// let new_token = config.refresh_access_token(refresh_token).await?;
    ///
    /// println!("New access token: {}", new_token.access_token);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::OAuth`] if Tumblr rejects the refresh token. The
    /// error code is `invalid_grant` if the token has expired or was revoked.
    pub async fn refresh_access_token(
        &self,
        refresh_token: impl Into<String>,
    ) -> CrabResult<OAuth2Token> {
        let http_client = self.http_client()?;
        let token_result = self
            .basic_client()
            .exchange_refresh_token(&oauth2::RefreshToken::new(refresh_token.into()))
            .request_async(&|request| send_token_request(http_client.clone(), request))
            .await
            .map_err(token_error)?;

        Ok(OAuth2Token {
            access_token: token_result.access_token().secret().clone(),
            refresh_token: token_result.refresh_token().map(|t| t.secret().clone()),
            expires_in: token_result.expires_in().map(|d| d.as_secs()),
        })
    }
}

/// Sends an `oauth2` token request through crabrave's HTTP client.
///
/// `oauth2` only implements its client trait for the reqwest version it was built
/// against (0.12), so its requests and responses are converted here instead.
async fn send_token_request(
    client: reqwest::Client,
    request: HttpRequest,
) -> CrabResult<HttpResponse> {
    let response = client
        .execute(request.try_into().map_err(CrabError::http)?)
        .await
        .map_err(CrabError::http)?;

    Crabrave::check_rate_limit(&response)?;

    let status = response.status();
    let headers = response.headers().clone();
    let body = response.bytes().await.map_err(CrabError::http)?.to_vec();

    // `oauth2` drops the status of an error that isn't in OAuth's format, such
    // as a gateway's error page.
    if !status.is_success() && serde_json::from_slice::<BasicErrorResponse>(&body).is_err() {
        parse_response_bytes_with_status::<EmptyResponse>(&body, status.as_u16())?;
    }

    let mut token_response = HttpResponse::new(body);
    *token_response.status_mut() = status;
    *token_response.headers_mut() = headers;
    Ok(token_response)
}

/// Converts a failed token request, keeping transport failures as they are so that
/// callers can tell them from a rejected grant.
fn token_error(error: RequestTokenError<CrabError, BasicErrorResponse>) -> CrabError {
    match error {
        RequestTokenError::Request(error) => error,
        RequestTokenError::ServerResponse(response) => CrabError::OAuth {
            error: response.error().as_ref().to_string(),
            description: response.error_description().cloned(),
        },
        // The parse error's source is left out because it can quote the body,
        // which may hold a token.
        error => CrabError::InvalidResponse(format!("token request: {error}")),
    }
}

/// OAuth2 token information
///
/// Contains the access token and optional refresh token received from Tumblr.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct OAuth2Token {
    /// The access token used to authenticate API requests
    pub access_token: String,
    /// Optional refresh token to get new access tokens
    pub refresh_token: Option<String>,
    /// Optional token expiration time in seconds
    pub expires_in: Option<u64>,
}

impl OAuth2Token {
    /// Checks if the token has an expiration time
    pub fn has_expiration(&self) -> bool {
        self.expires_in.is_some()
    }

    /// Checks if a refresh token is available
    pub fn can_refresh(&self) -> bool {
        self.refresh_token.is_some()
    }
}

/// Gets the authorization code from the URL that Tumblr redirected the user to
///
/// Pass the code to [`OAuth2Config::exchange_code`].
///
/// # Arguments
///
/// * `callback_url` - The URL that was requested, with its query. The path and
///   query alone are enough, such as `/callback?code=...&state=...`.
/// * `expected_state` - The CSRF token from [`OAuth2Config::authorize_url`],
///   as stored for this user
///
/// # Example
///
/// ```
/// use crabrave::oauth::callback_code;
///
/// let code = callback_code("http://localhost/callback?code=abc123&state=xyz789", "xyz789")?;
/// assert_eq!(code, "abc123");
/// # Ok::<(), crabrave::CrabError>(())
/// ```
///
/// # Errors
///
/// - [`CrabError::OAuth`] if Tumblr reports an error, for example because the
///   user declined
/// - [`CrabError::OAuthStateMismatch`] if the state isn't the expected one
/// - [`CrabError::InvalidParameter`] or [`CrabError::Url`] if the URL isn't a
///   login callback
pub fn callback_code(callback_url: &str, expected_state: &str) -> CrabResult<String> {
    // Web servers usually pass on only the path and query.
    let url = url::Url::parse("http://localhost")?.join(callback_url)?;
    let param = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };

    if let Some(error) = param("error") {
        return Err(CrabError::OAuth {
            error,
            description: param("error_description"),
        });
    }
    let code = param("code").ok_or_else(|| {
        CrabError::InvalidParameter("the callback URL has no authorization code".to_string())
    })?;
    // An empty expected state would match a callback that anyone could make.
    if expected_state.is_empty() || param("state").as_deref() != Some(expected_state) {
        return Err(CrabError::OAuthStateMismatch);
    }
    Ok(code)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_string_contains, header, method};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_config() -> OAuth2Config {
        OAuth2Config::new(
            "key",
            "secret",
            "http://localhost/callback",
            vec![OAuthScope::Basic],
        )
        .unwrap()
    }

    #[tokio::test]
    async fn test_token_request_round_trip() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(header("user-agent", crate::DEFAULT_USER_AGENT))
            .and(header("content-type", "application/x-www-form-urlencoded"))
            .and(body_string_contains("grant_type=authorization_code"))
            .and(body_string_contains("code=the_code"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "access",
                "refresh_token": "refresh",
                "token_type": "bearer",
                "expires_in": 2520,
            })))
            .expect(1)
            .mount(&server)
            .await;

        let config = test_config();
        let http_client = config.http_client().unwrap();
        let token = config
            .basic_client()
            .set_token_uri(TokenUrl::new(server.uri()).unwrap())
            .exchange_code(AuthorizationCode::new("the_code".to_string()))
            .request_async(&|request| send_token_request(http_client.clone(), request))
            .await
            .unwrap();

        assert_eq!(token.access_token().secret(), "access");
        assert_eq!(token.refresh_token().unwrap().secret(), "refresh");
        assert_eq!(token.expires_in().unwrap().as_secs(), 2520);
    }

    #[tokio::test]
    async fn test_token_request_preserves_error_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "error": "invalid_grant",
                "error_description": "Code has expired",
            })))
            .mount(&server)
            .await;

        let config = test_config();
        let http_client = config.http_client().unwrap();
        let error = config
            .basic_client()
            .set_token_uri(TokenUrl::new(server.uri()).unwrap())
            .exchange_code(AuthorizationCode::new("stale".to_string()))
            .request_async(&|request| send_token_request(http_client.clone(), request))
            .await
            .unwrap_err();

        let oauth2::RequestTokenError::ServerResponse(response) = error else {
            panic!("expected the server's OAuth error, got {error:?}");
        };
        assert_eq!(
            response.error_description().map(String::as_str),
            Some("Code has expired")
        );
    }

    async fn failed_refresh(response: ResponseTemplate) -> CrabError {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(response)
            .mount(&server)
            .await;

        let config = test_config();
        let http_client = config.http_client().unwrap();
        config
            .basic_client()
            .set_token_uri(TokenUrl::new(server.uri()).unwrap())
            .exchange_refresh_token(&oauth2::RefreshToken::new("stale".to_string()))
            .request_async(&|request| send_token_request(http_client.clone(), request))
            .await
            .map_err(token_error)
            .unwrap_err()
    }

    #[tokio::test]
    async fn test_rejected_token_request_keeps_the_oauth_code() {
        let body = serde_json::json!({
            "error": "invalid_grant",
            "error_description": "Refresh token has expired",
        });
        let error = failed_refresh(ResponseTemplate::new(400).set_body_json(body)).await;

        assert_eq!(
            error.to_string(),
            "OAuth error: invalid_grant: Refresh token has expired"
        );
        let CrabError::OAuth {
            error, description, ..
        } = error
        else {
            panic!("expected an OAuth error, got {error:?}");
        };
        assert_eq!(error, "invalid_grant");
        assert_eq!(description.as_deref(), Some("Refresh token has expired"));

        let body = serde_json::json!({ "error": "invalid_client" });
        let error = failed_refresh(ResponseTemplate::new(401).set_body_json(body)).await;
        assert_eq!(error.to_string(), "OAuth error: invalid_client");
    }

    #[tokio::test]
    async fn test_outage_is_not_a_rejected_token_request() {
        let error =
            failed_refresh(ResponseTemplate::new(502).set_body_string("<html>Bad Gateway")).await;
        let CrabError::Api {
            status, message, ..
        } = error
        else {
            panic!("expected an API error, got {error:?}");
        };
        assert_eq!(status, 502);
        assert!(message.contains("Bad Gateway"), "{message}");

        let body = serde_json::json!({
            "meta": { "status": 401, "msg": "Unauthorized" },
            "response": [],
        });
        let error = failed_refresh(ResponseTemplate::new(401).set_body_json(body)).await;
        assert!(
            matches!(error, CrabError::Api { status: 401, .. }),
            "{error:?}"
        );

        let error =
            failed_refresh(ResponseTemplate::new(429).insert_header("retry-after", "30")).await;
        assert!(
            matches!(
                error,
                CrabError::RateLimit {
                    retry_after: Some(30),
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn test_unreadable_token_response_is_an_invalid_response() {
        let body = serde_json::json!({ "access_token": "secret-token" });
        let error = failed_refresh(ResponseTemplate::new(200).set_body_json(body)).await;
        assert!(matches!(error, CrabError::InvalidResponse(_)), "{error:?}");
        assert!(!format!("{error:?} {error}").contains("secret-token"));
    }

    #[test]
    fn test_token_futures_are_send() {
        fn assert_send<T: Send>(_: &T) {}
        let config = test_config();
        assert_send(&config.exchange_code("code"));
        assert_send(&config.refresh_access_token("token"));
    }

    #[test]
    fn test_oauth_config_creation() {
        let config = OAuth2Config::new(
            "key",
            "secret",
            "http://localhost/callback",
            vec![OAuthScope::Basic],
        )
        .unwrap();
        assert_eq!(config.client_id, "key");
        assert_eq!(config.client_secret, "secret");
        assert_eq!(config.redirect_uri(), "http://localhost/callback");
    }

    #[test]
    fn test_oauth_config_invalid_redirect_uri() {
        let result = OAuth2Config::new("key", "secret", "not a valid url", vec![OAuthScope::Basic]);
        assert!(result.is_err());
    }

    #[test]
    fn test_authorize_url_generation() {
        let config = OAuth2Config::new(
            "key",
            "secret",
            "http://localhost/callback",
            vec![OAuthScope::Basic],
        )
        .unwrap();
        let (auth_url, csrf_token) = config.authorize_url();

        assert!(auth_url.contains("https://www.tumblr.com/oauth2/authorize"));
        assert!(auth_url.contains("client_id=key"));
        assert!(auth_url.contains("redirect_uri="));
        assert!(!csrf_token.is_empty());
    }

    #[test]
    fn test_oauth_token_helpers() {
        let token = OAuth2Token {
            access_token: "token".to_string(),
            refresh_token: Some("refresh".to_string()),
            expires_in: Some(3600),
        };

        assert!(token.has_expiration());
        assert!(token.can_refresh());

        let token_no_refresh = OAuth2Token {
            access_token: "token".to_string(),
            refresh_token: None,
            expires_in: None,
        };

        assert!(!token_no_refresh.has_expiration());
        assert!(!token_no_refresh.can_refresh());
    }
}
