//! # Crabrave
//!
//! An ergonomic Rust HTTP client for the Tumblr API.
//!
//! Inspired by [Octocrab](https://github.com/XAMPPRocky/octocrab), Crabrave provides
//! a type-safe, async interface for interacting with Tumblr's REST API.
//!
//! ## Quick Start
//!
//! ### Using Existing Credentials
//!
//! ```
//! use crabrave::Crabrave;
//!
//! // Build a client with OAuth2 credentials
//! let crab = Crabrave::builder()
//!     .consumer_key("your_consumer_key")
//!     .consumer_secret("your_consumer_secret")
//!     .access_token("your_access_token")
//!     .build()?;
//!
//! // Use the client (requires async runtime)
//! // let blog = crab.blogs("staff").info().await?;
//! # Ok::<(), crabrave::CrabError>(())
//! ```
//!
//! ### API-Key-Only (No OAuth)
//!
//! A consumer key alone is enough to call the handful of endpoints Tumblr
//! serves without authentication: tagged search, and blog info/posts/likes/avatar.
//! Everything else requires the full OAuth2 credentials above.
//!
//! ```
//! use crabrave::Crabrave;
//!
//! let crab = Crabrave::builder()
//!     .consumer_key("your_consumer_key")
//!     .build()?;
//!
//! // let blog = crab.blogs("staff").info().await?;
//! # Ok::<(), crabrave::CrabError>(())
//! ```
//!
//! ### OAuth2 Flow (Getting Tokens)
//!
//! ```no_run
//! use crabrave::oauth::{OAuth2Config, OAuthScope};
//! use crabrave::Crabrave;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! // 1. Create OAuth2 config
//! let config = OAuth2Config::new(
//!     "your_consumer_key",
//!     "your_consumer_secret",
//!     "http://localhost:8080/callback",
//!     vec![OAuthScope::Basic],
//!     
//! )?;
//!
//! // 2. Generate authorization URL
//! let (auth_url, csrf_token) = config.authorize_url();
//! println!("Visit: {}", auth_url);
//! // Direct user to auth_url, they'll be redirected back with a code
//!
//! // 3. Exchange authorization code for token
//! let code = "code_from_callback";
//! let token = config.exchange_code(code).await?;
//!
//! // 4. Create client with the token
//! let crab = Crabrave::builder()
//!     .consumer_key("your_consumer_key")
//!     .consumer_secret("your_consumer_secret")
//!     .access_token(&token.access_token)
//!     .build()?;
//!
//! // 5. Use the client
//! let blog = crab.blogs("staff").info().await?;
//! # Ok(())
//! # }
//! ```

mod error;
pub mod handlers;
mod http;
pub mod media;
pub mod models;
pub mod npf;
pub mod oauth;
mod page;
mod path;
mod response;
mod text_enum;

pub use error::{ApiErrorDetail, CrabError, CrabResult};
pub use handlers::{Blogs, Communities, Users};
pub use models::{Blog, BlogIdentifier, PostId, User};
pub use response::EmptyResponse;

use reqwest::header::{AUTHORIZATION, HeaderMap};
use serde::{Deserialize, Deserializer};
use std::sync::Arc;
use std::time::Duration;

use crate::handlers::blog::Avatar;
use crate::http::HttpSettings;

/// Base URL for the Tumblr API v2
pub const BASE_API_URL: &str = "https://api.tumblr.com/v2";

/// OAuth2 authorization endpoint
pub const OAUTH_AUTHORIZE_URL: &str = "https://www.tumblr.com/oauth2/authorize";

/// OAuth2 token endpoint
pub const OAUTH_TOKEN_URL: &str = "https://api.tumblr.com/v2/oauth2/token";

/// Default User-Agent header value
pub(crate) const DEFAULT_USER_AGENT: &str = concat!(
    "crabrave/",
    env!("CARGO_PKG_VERSION"),
    " (Rust HTTP Client for Tumblr)"
);

/// Authentication credentials for the Tumblr API
#[derive(Clone)]
struct Auth {
    consumer_key: String,
    #[allow(dead_code)] // Stored for potential token refresh, but not used in requests
    consumer_secret: Option<String>,
    access_token: Option<String>,
}

/// The main client for interacting with the Tumblr API
#[derive(Clone)]
pub struct Crabrave {
    client: reqwest::Client,
    /// Like `client`, but returns redirects instead of following them.
    no_redirect_client: reqwest::Client,
    base_url: String,
    auth: Arc<Auth>,
}

impl Crabrave {
    /// Creates a new builder for constructing a `Crabrave` client
    ///
    /// # Example
    ///
    /// ```no_run
    /// use crabrave::Crabrave;
    ///
    /// let crab = Crabrave::builder()
    ///     .consumer_key("key")
    ///     .consumer_secret("secret")
    ///     .access_token("token")
    ///     .build()?;
    /// # Ok::<(), crabrave::CrabError>(())
    /// ```
    pub fn builder() -> CrabraveBuilder {
        CrabraveBuilder::new()
    }

    /// Gets the base URL for API requests
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Creates an API accessor for blog-related operations
    ///
    /// # Arguments
    ///
    /// * `identifier` - Blog identifier (name, hostname, or UUID)
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder().consumer_key("key").build()?;
    /// // Using blog name
    /// let info = crab.blogs("staff").info().await?;
    ///
    /// // Using hostname
    /// let info = crab.blogs("staff.tumblr.com").info().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn blogs(&self, identifier: impl Into<BlogIdentifier>) -> Blogs {
        Blogs::new(self.clone(), identifier.into())
    }

    /// Creates an API accessor for user-related operations
    ///
    /// This provides access to the authenticated user's dashboard,
    /// likes, following list, and other user-specific operations.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder()
    /// #     .consumer_key("key")
    /// #     .consumer_secret("secret")
    /// #     .access_token("token")
    /// #     .build()?;
    /// // Get user info
    /// let info = crab.users().info().await?;
    ///
    /// // Get dashboard posts
    /// let posts = crab.users().dashboard().limit(20).send().await?;
    ///
    /// // Follow a blog
    /// crab.users().follow("staff").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn users(&self) -> Users {
        Users::new(self.clone())
    }

    /// Creates an API accessor for searching posts by tag
    ///
    /// This provides access to public posts across the platform that have been
    /// tagged with a specific tag.
    ///
    /// # Arguments
    ///
    /// * `tag` - The tag to search for
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder().consumer_key("key").build()?;
    /// // Search for posts tagged with "photography"
    /// let posts = crab.tagged("photography").limit(20).send().await?;
    ///
    /// for post in posts.posts {
    ///     println!("Post from {}: {}", post.blog_name, post.id);
    /// }
    ///
    /// // Search with timestamp filter
    /// let older_posts = crab.tagged("art").before(1234567890).send().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn tagged(&self, tag: impl Into<String>) -> handlers::tagged::TaggedBuilder {
        handlers::tagged::TaggedBuilder::new(self.clone(), tag.into())
    }

    /// Creates an API accessor for community operations
    ///
    /// This provides access to community timelines, membership management,
    /// and member lists.
    ///
    /// # Arguments
    ///
    /// * `handle` - Community handle/identifier
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder()
    /// #     .consumer_key("key")
    /// #     .consumer_secret("secret")
    /// #     .access_token("token")
    /// #     .build()?;
    /// // Get community timeline
    /// let timeline = crab.communities("rust-community")
    ///     .timeline()
    ///     .send()
    ///     .await?;
    ///
    /// // Join a community
    /// crab.communities("rust-community").join().await?;
    ///
    /// // Get community members
    /// let members = crab.communities("rust-community")
    ///     .members()
    ///     .page(1)
    ///     .send()
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn communities(&self, handle: impl Into<String>) -> Communities {
        Communities::new(self.clone(), handle.into())
    }

    /// Sends a GET request to an endpoint this crate has no dedicated method for.
    ///
    /// The request carries this client's authentication and User-Agent, and
    /// `parameters`, if given, are serialized into the query string. The `response`
    /// field of Tumblr's reply is deserialized into `T`; use [`serde_json::Value`] if
    /// you don't know its shape.
    ///
    /// `route` is relative to the API's base URL, as in `"user/info"`. It may include
    /// a query string, and the `href` of a pagination [`Link`](models::Link) works
    /// as it is. Percent-encode any part of it that comes from user input.
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::InvalidParameter`] if `route` names a host, because the
    /// credentials are only meant for the Tumblr API. Otherwise it fails in the same
    /// ways as the dedicated methods, including [`CrabError::RateLimit`] and
    /// [`CrabError::Api`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example(crab: Crabrave) -> Result<(), crabrave::CrabError> {
    /// #[derive(serde::Deserialize)]
    /// struct Widget {
    ///     name: String,
    /// }
    ///
    /// let widget: Widget = crab.get("blog/staff/widget", Some(&[("limit", 20)])).await?;
    ///
    /// // Without parameters, the compiler needs a type for the `None`.
    /// let widget: Widget = crab.get("blog/staff/widget", None::<&()>).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get<T, P>(&self, route: impl AsRef<str>, parameters: Option<&P>) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        P: serde::Serialize + ?Sized,
    {
        let mut request = self.request(reqwest::Method::GET, route.as_ref())?;
        if let Some(parameters) = parameters {
            request = request.query(parameters);
        }

        Self::handle_response(request.send().await.map_err(CrabError::http)?).await
    }

    /// Sends a POST request to an endpoint this crate has no dedicated method for.
    ///
    /// `body`, if given, is sent as JSON. See [`get`](Self::get) for how `route` is
    /// interpreted and how the response is handled.
    pub async fn post<T, B>(&self, route: impl AsRef<str>, body: Option<&B>) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize + ?Sized,
    {
        self.send_json(reqwest::Method::POST, route.as_ref(), body)
            .await
    }

    /// Sends a PUT request to an endpoint this crate has no dedicated method for.
    ///
    /// `body`, if given, is sent as JSON. See [`get`](Self::get) for how `route` is
    /// interpreted and how the response is handled.
    pub async fn put<T, B>(&self, route: impl AsRef<str>, body: Option<&B>) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize + ?Sized,
    {
        self.send_json(reqwest::Method::PUT, route.as_ref(), body)
            .await
    }

    /// Sends a PATCH request to an endpoint this crate has no dedicated method for.
    ///
    /// `body`, if given, is sent as JSON. See [`get`](Self::get) for how `route` is
    /// interpreted and how the response is handled.
    pub async fn patch<T, B>(&self, route: impl AsRef<str>, body: Option<&B>) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize + ?Sized,
    {
        self.send_json(reqwest::Method::PATCH, route.as_ref(), body)
            .await
    }

    /// Sends a DELETE request to an endpoint this crate has no dedicated method for.
    ///
    /// `body`, if given, is sent as JSON. See [`get`](Self::get) for how `route` is
    /// interpreted and how the response is handled.
    pub async fn delete<T, B>(&self, route: impl AsRef<str>, body: Option<&B>) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize + ?Sized,
    {
        self.send_json(reqwest::Method::DELETE, route.as_ref(), body)
            .await
    }

    async fn send_json<T, B>(
        &self,
        method: reqwest::Method,
        route: &str,
        body: Option<&B>,
    ) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize + ?Sized,
    {
        let mut request = self.request(method, route)?;
        if let Some(body) = body {
            request = request.json(body);
        }

        Self::handle_response(request.send().await.map_err(CrabError::http)?).await
    }

    /// Starts an authenticated request to a caller-supplied route.
    fn request(&self, method: reqwest::Method, route: &str) -> CrabResult<reqwest::RequestBuilder> {
        let url = self.url(relative_route(route)?);
        Ok(self.apply_auth(self.client.request(method, url)))
    }

    /// Constructs a full URL for an API endpoint
    ///
    /// # Arguments
    ///
    /// * `path` - The API endpoint path (e.g., "/blog/staff/info")
    pub(crate) fn url(&self, path: &str) -> String {
        let path = path.trim_start_matches('/');
        format!("{}/{}", self.base_url, path)
    }

    /// Applies this client's authentication to a request.
    ///
    /// With an access token, requests carry OAuth2 Bearer authentication.
    /// Without one, the consumer key is sent as the `api_key` query
    /// parameter instead, which Tumblr accepts on a subset of read-only
    /// public endpoints. Appending a query pair after a builder that already
    /// has one (e.g. `get_with_query`) merges rather than overwrites, so this
    /// is safe to chain after any existing `.query(...)` call.
    fn apply_auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.auth.access_token {
            Some(access_token) => request.header(AUTHORIZATION, format!("Bearer {access_token}")),
            None => request.query(&[("api_key", &self.auth.consumer_key)]),
        }
    }

    /// Checks if the response indicates rate limiting and returns an error if so.
    fn check_rate_limit(response: &reqwest::Response) -> CrabResult<()> {
        fn get_header_number_value(header_name: &str, headers: &HeaderMap) -> Option<u64> {
            headers
                .get(header_name)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
        }

        if response.status().as_u16() == 429 {
            let headers = response.headers();

            // The reset for an exhausted window (remaining == 0), if the API
            // sent both headers for it.
            let exhausted_window_reset = |window: &str| {
                (get_header_number_value(&format!("x-ratelimit-{window}-remaining"), headers)
                    == Some(0))
                .then(|| get_header_number_value(&format!("x-ratelimit-{window}-reset"), headers))
                .flatten()
            };

            // An explicit Retry-After (delta-seconds; a non-numeric HTTP-date
            // form is ignored) is the server's direct instruction, so it wins.
            // Otherwise infer from the x-ratelimit-* windows, longest first:
            // if the daily quota is spent, waiting out an hourly or per-minute
            // reset won't help.
            let retry_after = get_header_number_value("retry-after", headers)
                .or_else(|| exhausted_window_reset("perday"))
                .or_else(|| exhausted_window_reset("perhour"))
                .or_else(|| exhausted_window_reset("perminute"));

            return Err(CrabError::RateLimit { retry_after });
        }
        Ok(())
    }

    /// Turns a raw `reqwest::Response` into a parsed API result.
    ///
    /// Rate limiting is checked before anything else so a 429 always surfaces
    /// as `CrabError::RateLimit` rather than being swallowed into a generic
    /// `Api` error; the HTTP status is then carried alongside the body so a
    /// non-JSON error page (e.g. from a CDN) can still report its status.
    async fn handle_response<T: serde::de::DeserializeOwned>(
        response: reqwest::Response,
    ) -> CrabResult<T> {
        Self::check_rate_limit(&response)?;

        let status = response.status().as_u16();
        let bytes = response.bytes().await.map_err(CrabError::http)?;

        response::parse_response_bytes_with_status(&bytes, status)
    }

    /// Makes a GET request to the API
    ///
    /// This is an internal helper method used by handlers.
    #[allow(dead_code)]
    pub(crate) async fn get_path<T>(&self, path: &str) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
    {
        let url = self.url(path);
        let request = self.apply_auth(self.client.get(&url));
        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    /// Makes a GET request with query parameters to the API
    ///
    /// This is an internal helper method used by handlers.
    /// The query parameter is serialized using serde, allowing for type-safe
    /// query parameters with automatic URL encoding.
    #[allow(dead_code)]
    pub(crate) async fn get_with_query<T, Q>(&self, path: &str, query: &Q) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        Q: serde::Serialize,
    {
        let base_url = self.url(path);

        let request = self.apply_auth(self.client.get(&base_url).query(query));

        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    pub(crate) async fn delete_with_query<T, Q>(&self, path: &str, query: &Q) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        Q: serde::Serialize,
    {
        let base_url = self.url(path);

        let request = self.apply_auth(self.client.delete(&base_url).query(query));

        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    /// Fetches the image that the avatar endpoint redirects to.
    pub(crate) async fn get_avatar(&self, path: &str) -> CrabResult<Avatar> {
        let request = self.apply_auth(self.client.get(self.url(path)));
        let response = request.send().await.map_err(CrabError::http)?;
        if !response.status().is_success() {
            return Err(Self::avatar_error(response).await);
        }

        // Blogs keep their avatars in different formats, so any image will do.
        let content_type = media_type(&response);
        if !content_type.starts_with("image/") {
            return Err(CrabError::InvalidResponse(format!(
                "expected an image as the avatar, got {content_type:?}"
            )));
        }
        let bytes = response.bytes().await.map_err(CrabError::http)?.to_vec();
        Ok(Avatar {
            content_type,
            bytes,
        })
    }

    /// Reads where the avatar endpoint redirects to, without going there.
    pub(crate) async fn get_avatar_url(&self, path: &str) -> CrabResult<String> {
        let request = self.apply_auth(self.no_redirect_client.get(self.url(path)));
        let response = request.send().await.map_err(CrabError::http)?;
        let status = response.status();
        if status.is_client_error() || status.is_server_error() {
            return Err(Self::avatar_error(response).await);
        }

        response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|location| location.to_str().ok())
            .and_then(|location| response.url().join(location).ok())
            .map(String::from)
            .ok_or_else(|| {
                CrabError::InvalidResponse(format!(
                    "expected a redirect to the avatar, got status {status} without a valid location"
                ))
            })
    }

    /// Describes a failed avatar request, whose body can be an image, an HTML
    /// page or a JSON envelope.
    async fn avatar_error(response: reqwest::Response) -> CrabError {
        if let Err(error) = Self::check_rate_limit(&response) {
            return error;
        }
        let status = response.status().as_u16();
        let content_type = media_type(&response);
        let bytes = match response.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => return CrabError::http(error),
        };

        let message = if content_type.starts_with("image/") {
            format!("unexpected {content_type} response body")
        } else {
            match response::parse_response_bytes_with_status::<serde_json::Value>(&bytes, status) {
                Err(error) => return error,
                Ok(_) => "unexpected success envelope".to_string(),
            }
        };
        CrabError::Api {
            status,
            message,
            errors: Vec::new(),
        }
    }

    /// Makes a POST request to the API
    ///
    /// This is an internal helper method used by handlers.
    #[allow(dead_code)]
    pub(crate) async fn post_json<T, B>(&self, path: &str, body: &B) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize,
    {
        let url = self.url(path);
        let request = self.apply_auth(self.client.post(&url).json(body));
        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    /// Makes a PUT request to the API
    ///
    /// This is an internal helper method used by handlers.
    #[allow(dead_code)]
    pub(crate) async fn put_json<T, B>(&self, path: &str, body: &B) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize,
    {
        let url = self.url(path);
        let request = self.apply_auth(self.client.put(&url).json(body));
        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    /// Makes a multipart/form-data request to the API using the given HTTP method.
    ///
    /// This is used for uploading media files along with post content.
    /// The request includes a "json" field containing the serialized body,
    /// plus additional fields for each media file keyed by their identifier.
    async fn send_multipart<T, B>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: &B,
        media_sources: Vec<(String, media::MediaSource)>,
    ) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize,
    {
        let url = self.url(path);

        // Build multipart form
        let mut form = reqwest::multipart::Form::new();

        // Add JSON part
        let json_str = serde_json::to_string(body).map_err(|e| {
            CrabError::InvalidRequest(format!("failed to serialize request body: {e}"))
        })?;
        let json_part = reqwest::multipart::Part::text(json_str)
            .mime_str("application/json")
            .map_err(|e| CrabError::InvalidRequest(format!("failed to build JSON part: {e}")))?;
        form = form.part("json", json_part);

        // Add media parts
        for (identifier, source) in media_sources {
            let filename = source.filename().to_string();
            let mime_type = source.mime_type().map(str::to_owned);

            let mut part = reqwest::multipart::Part::bytes(source.into_bytes()).file_name(filename);

            if let Some(mime_type) = mime_type {
                part = part.mime_str(&mime_type).map_err(|e| {
                    CrabError::InvalidRequest(format!("invalid MIME type '{mime_type}': {e}"))
                })?;
            }

            form = form.part(identifier, part);
        }

        let request = self.apply_auth(self.client.request(method.clone(), &url).multipart(form));
        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    /// Makes a POST request with multipart/form-data to the API
    pub(crate) async fn post_multipart<T, B>(
        &self,
        path: &str,
        body: &B,
        media_sources: Vec<(String, media::MediaSource)>,
    ) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize,
    {
        self.send_multipart(reqwest::Method::POST, path, body, media_sources)
            .await
    }

    /// Makes a PUT request with multipart/form-data to the API
    pub(crate) async fn put_multipart<T, B>(
        &self,
        path: &str,
        body: &B,
        media_sources: Vec<(String, media::MediaSource)>,
    ) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize,
    {
        self.send_multipart(reqwest::Method::PUT, path, body, media_sources)
            .await
    }

    /// Makes a DELETE request to the API
    ///
    /// This is an internal helper method used by handlers.
    #[allow(dead_code)]
    pub(crate) async fn delete_path<T>(&self, path: &str) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
    {
        let url = self.url(path);
        let request = self.apply_auth(self.client.delete(&url));
        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }

    /// Makes a DELETE request with a JSON body to the API
    ///
    /// This is an internal helper method used by handlers.
    pub(crate) async fn delete_with_body<T, B>(&self, path: &str, body: &B) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        B: serde::Serialize,
    {
        let url = self.url(path);
        let request = self.apply_auth(self.client.delete(&url).json(body));
        let response = request.send().await.map_err(CrabError::http)?;

        Self::handle_response(response).await
    }
}

/// Checks that a caller-supplied route is relative, and returns it relative to the
/// API's base URL.
///
/// The `href` of a pagination link starts with `/v2/`, which the base URL already
/// ends in, so that prefix is dropped.
fn relative_route(route: &str) -> CrabResult<&str> {
    let has_scheme = !matches!(
        url::Url::parse(route),
        Err(url::ParseError::RelativeUrlWithoutBase)
    );
    if has_scheme || route.starts_with("//") || route.starts_with(r"\\") {
        return Err(CrabError::InvalidParameter(format!(
            "route must be relative to the API's base URL, got {route:?}"
        )));
    }

    let route = route.trim_start_matches('/');
    Ok(route.strip_prefix("v2/").unwrap_or(route))
}

/// Builder for constructing a `Crabrave` client
///
/// This builder allows you to configure authentication credentials and client settings
/// before building the final client instance.
pub struct CrabraveBuilder {
    consumer_key: Option<String>,
    consumer_secret: Option<String>,
    access_token: Option<String>,
    base_url: Option<String>,
    http: HttpSettings,
    /// Cookie strings, each with the URL it belongs to
    #[cfg(feature = "cookies")]
    cookies: Vec<(String, String)>,
}

impl CrabraveBuilder {
    /// Creates a new builder with default settings
    fn new() -> Self {
        Self {
            consumer_key: None,
            consumer_secret: None,
            access_token: None,
            base_url: None,
            http: HttpSettings::default(),
            #[cfg(feature = "cookies")]
            cookies: Vec::new(),
        }
    }

    /// Sets the OAuth consumer key (also known as API key or client ID)
    ///
    /// This is required for all authentication methods.
    pub fn consumer_key(mut self, key: impl Into<String>) -> Self {
        self.consumer_key = Some(key.into());
        self
    }

    /// Sets the OAuth consumer secret (also known as API secret or client secret)
    ///
    /// This is required for OAuth authentication.
    pub fn consumer_secret(mut self, secret: impl Into<String>) -> Self {
        self.consumer_secret = Some(secret.into());
        self
    }

    /// Sets the OAuth access token
    ///
    /// This is the token obtained after completing the OAuth flow.
    pub fn access_token(mut self, token: impl Into<String>) -> Self {
        self.access_token = Some(token.into());
        self
    }

    /// Sets a custom User-Agent header
    ///
    /// If not set, a default User-Agent will be used.
    /// Note: Tumblr requires a User-Agent header and may suspend applications without one.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.http.user_agent = Some(user_agent.into());
        self
    }

    /// Sets a custom base URL for API requests
    ///
    /// This is primarily useful for testing. The default is the official Tumblr API URL.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    /// Limits how long a request may take in total, from connecting to reading the
    /// last byte of the response
    ///
    /// This includes uploading media, so leave room for large files. There is no
    /// limit by default.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.http.timeout = Some(timeout);
        self
    }

    /// Limits how long connecting to the server may take
    ///
    /// There is no limit by default.
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.http.connect_timeout = Some(timeout);
        self
    }

    /// Limits how long to wait for more of the response to arrive
    ///
    /// The time starts over whenever data is received. Waiting for the response to
    /// begin counts too, and so does the upload before it. There is no limit by
    /// default.
    pub fn read_timeout(mut self, timeout: Duration) -> Self {
        self.http.read_timeout = Some(timeout);
        self
    }

    /// Sends all requests through a proxy
    ///
    /// # Arguments
    ///
    /// * `url` - The proxy's URL, such as `"http://user:password@proxy.example.com:8080"`
    ///
    /// By default, the system's proxy settings are used.
    pub fn proxy(mut self, url: impl Into<String>) -> Self {
        self.http.proxy = Some(url.into());
        self
    }

    /// Adds a cookie to send with requests.
    ///
    /// The cookie is associated with the given URL for domain matching.
    /// Since the client only ever requests `api.tumblr.com`, `url` must be
    /// scoped to that host (or the cookie must carry a `Domain=tumblr.com`
    /// attribute) for it to actually be sent.
    ///
    /// # Arguments
    ///
    /// * `cookie` - A cookie string in the format `"name=value"` (additional attributes like
    ///   `Path`, `Domain`, etc. may also be included)
    /// * `url` - The URL to associate the cookie with. [`build`](Self::build) returns
    ///   [`CrabError::Url`] if it is invalid
    ///
    /// # Example
    ///
    /// ```no_run
    /// use crabrave::Crabrave;
    ///
    /// let crab = Crabrave::builder()
    ///     .consumer_key("key")
    ///     .consumer_secret("secret")
    ///     .access_token("token")
    ///     .add_cookie("session_id=abc123", "https://api.tumblr.com")
    ///     .add_cookie("pfp=xyz789", "https://api.tumblr.com")
    ///     .build()?;
    /// # Ok::<(), crabrave::CrabError>(())
    /// ```
    #[cfg(feature = "cookies")]
    pub fn add_cookie(mut self, cookie: impl Into<String>, url: impl Into<String>) -> Self {
        self.cookies.push((cookie.into(), url.into()));
        self
    }

    /// Builds the `Crabrave` client
    ///
    /// Only a consumer key is required. Whether an access token is also set
    /// determines which of two authentication modes the client uses:
    ///
    /// - **OAuth (consumer key + secret + access token):** full access,
    ///   required for anything that reads or writes authenticated data
    ///   (dashboard, likes, following, posting, communities, ...).
    /// - **API-key-only (consumer key alone):** requests carry the consumer
    ///   key as the `api_key` query parameter instead of a Bearer token. This
    ///   only works against the small set of endpoints Tumblr serves without
    ///   OAuth: tagged search, and blog info/posts/likes/avatar. Every other
    ///   endpoint will return a 401 from the API.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The consumer key is missing
    /// - The User-Agent, proxy URL or a cookie's URL is invalid
    /// - The HTTP client cannot be constructed
    pub fn build(self) -> CrabResult<Crabrave> {
        // Validate required credentials
        let consumer_key = self.consumer_key.ok_or(CrabError::MissingConsumerKey)?;

        let auth = Auth {
            consumer_key,
            consumer_secret: self.consumer_secret,
            access_token: self.access_token,
        };

        #[allow(unused_mut)]
        let mut client_builder = self.http.client_builder()?;
        #[allow(unused_mut)]
        let mut no_redirect_builder = self
            .http
            .client_builder()?
            .redirect(reqwest::redirect::Policy::none());

        #[cfg(feature = "cookies")]
        if !self.cookies.is_empty() {
            let jar = reqwest::cookie::Jar::default();
            for (cookie, url) in &self.cookies {
                jar.add_cookie_str(cookie, &url::Url::parse(url)?);
            }
            let jar = Arc::new(jar);
            client_builder = client_builder.cookie_provider(jar.clone());
            no_redirect_builder = no_redirect_builder.cookie_provider(jar);
        }

        let client = client_builder.build().map_err(CrabError::http_client)?;
        let no_redirect_client = no_redirect_builder
            .build()
            .map_err(CrabError::http_client)?;

        let base_url = self.base_url.unwrap_or_else(|| BASE_API_URL.to_string());

        Ok(Crabrave {
            client,
            no_redirect_client,
            base_url,
            auth: Arc::new(auth),
        })
    }
}

/// Returns the response's content type in lowercase, without parameters.
fn media_type(response: &reqwest::Response) -> String {
    response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// Deserializes a field that the API represents as "no value" via `null`, `{}`,
/// or `[]`, and as an actual value otherwise.
///
/// An untagged `enum { Value(T), Empty {} }` doesn't work here: variant order
/// means `Value(T)` is tried first, and since target types like
/// `TumblrmartAccessories` have `#[serde(default)]` on every field, `{}`
/// always matches `Value(T)` before `Empty` gets a chance, so the `Empty` arm
/// is unreachable and an explicit `null` fails both arms. Dispatching on the
/// raw `Value` directly avoids that ordering trap.
pub(crate) fn empty_object_as_none<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;

    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Object(map)) if map.is_empty() => Ok(None),
        Some(serde_json::Value::Array(arr)) if arr.is_empty() => Ok(None),
        Some(v) => serde_json::from_value(v)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

/// Deserializes an optional value that Tumblr sends as either a JSON string or
/// a number, keeping it as a `String`.
pub(crate) fn deserialize_opt_string_or_number<'de, D>(
    deserializer: D,
) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected either a string or number, got {}",
            kind_of(&other)
        ))),
    }
}

/// Custom deserializer for content blocks that handles both NPF arrays and legacy HTML strings.
/// Legacy posts have `content` as an HTML string, while NPF posts have it as an array of ContentBlock.
/// This deserializer returns the array for NPF posts and an empty Vec for legacy posts.
///
/// Uses explicit Value-based dispatch instead of an untagged enum so that
/// deserialization errors include the block index and type for easier debugging.
pub(crate) fn deserialize_content_blocks<'de, D>(
    deserializer: D,
) -> Result<Vec<npf::ContentBlock>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;

    match value {
        serde_json::Value::String(_) => Ok(Vec::new()), // Legacy HTML content
        serde_json::Value::Array(arr) => arr
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let block_type = v
                    .get("type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("unknown")
                    .to_owned();
                serde_json::from_value(v).map_err(|e| {
                    serde::de::Error::custom(format!(
                        "content block index {i} (type: {block_type}): {e}"
                    ))
                })
            })
            .collect(),
        other => Err(serde::de::Error::custom(format!(
            "expected array or string for content, got {}",
            kind_of(&other),
        ))),
    }
}

/// Returns a human-readable name for a JSON value kind.
pub(crate) fn kind_of(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

/// Compiles the README's examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_oauth2() {
        let result = Crabrave::builder()
            .consumer_key("test_key")
            .consumer_secret("test_secret")
            .access_token("test_token")
            .build();

        assert!(result.is_ok());
        let crab = result.unwrap();
        assert_eq!(crab.base_url(), BASE_API_URL);
    }

    #[test]
    fn test_builder_missing_consumer_key() {
        let result = Crabrave::builder()
            .consumer_secret("test_secret")
            .access_token("test_token")
            .build();

        assert!(matches!(result, Err(CrabError::MissingConsumerKey)));
    }

    #[test]
    fn test_builder_custom_user_agent() {
        let result = Crabrave::builder()
            .consumer_key("test_key")
            .consumer_secret("test_secret")
            .access_token("test_access_token")
            .user_agent("CustomAgent/1.0")
            .build();

        assert!(result.is_ok());
    }
}
