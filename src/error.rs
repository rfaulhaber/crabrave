//! Error types for the Crabrave library

use thiserror::Error;

/// A specialized `Result` type for Crabrave operations
pub type CrabResult<T> = Result<T, CrabError>;

/// Errors that can occur when using the Crabrave client
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CrabError {
    /// Missing consumer key (API key) in builder
    #[error("Missing consumer key (API key)")]
    MissingConsumerKey,

    /// Invalid User-Agent header value
    #[error("Invalid User-Agent header value")]
    InvalidUserAgent,

    /// HTTP client construction error
    #[error("Failed to construct HTTP client: {0}")]
    HttpClient(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// HTTP request error, such as a failed connection or a timeout
    ///
    /// See [`is_timeout`](Self::is_timeout) to recognize timeouts.
    #[error("HTTP request failed: {0}")]
    Http(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// API returned an error response
    #[error("API error (status {status}): {message}")]
    #[non_exhaustive]
    Api {
        /// HTTP status code
        status: u16,
        /// Error message from the API
        message: String,
        /// Detailed error objects from the response body's `errors` array
        errors: Vec<ApiErrorDetail>,
    },

    /// Rate limit exceeded
    #[error("Rate limit exceeded{}", .retry_after.map_or_else(String::new, |secs| format!("; retry after {secs} seconds")))]
    #[non_exhaustive]
    RateLimit {
        /// Number of seconds to wait before retrying (if provided by API)
        retry_after: Option<u64>,
    },

    /// Tumblr rejected a login or a request for an OAuth token
    ///
    /// The `error` code `access_denied` means that the user declined.
    ///
    /// The `error` code `invalid_grant` means that the authorization code or
    /// refresh token is invalid, expired or revoked, so the user has to
    /// authorize the app again. The codes are defined in
    /// [RFC 6749](https://datatracker.ietf.org/doc/html/rfc6749#section-5.2).
    ///
    /// Other failures of a token request, such as a lost connection or an
    /// outage, are reported as they are for any other request.
    #[error("OAuth error: {error}{}", .description.as_ref().map_or_else(String::new, |text| format!(": {text}")))]
    #[non_exhaustive]
    OAuth {
        /// OAuth error code, such as `invalid_grant`
        error: String,
        /// Explanation of the error, if Tumblr sent one
        description: Option<String>,
    },

    /// A login callback doesn't have the state that the login was started with
    ///
    /// The callback may be forged, so its code must not be used. Start the
    /// login again.
    #[error("The state of the login callback is not the expected one")]
    OAuthStateMismatch,

    /// JSON serialization/deserialization error
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// I/O error reading local data (e.g. a media file)
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// URL parsing error
    #[error("Invalid URL: {0}")]
    Url(#[from] url::ParseError),

    /// The request could not be constructed before sending
    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    /// Invalid response from API
    #[error("Invalid API response: {0}")]
    InvalidResponse(String),

    /// Invalid parameter
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
}

impl CrabError {
    /// Checks if a request failed because it ran into a timeout
    pub fn is_timeout(&self) -> bool {
        match self {
            Self::Http(error) => error
                .downcast_ref::<reqwest::Error>()
                .is_some_and(reqwest::Error::is_timeout),
            _ => false,
        }
    }

    /// The status that the API responded with, if it responded with an error
    ///
    /// This is 429 for [`RateLimit`](Self::RateLimit). A 401 can mean that the
    /// access token has expired.
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Api { status, .. } => Some(*status),
            Self::RateLimit { .. } => Some(429),
            _ => None,
        }
    }

    pub(crate) fn http(mut error: reqwest::Error) -> Self {
        // The error message includes the URL, whose query string carries the
        // consumer key when there is no access token.
        if let Some(url) = error.url_mut() {
            url.set_query(None);
        }
        Self::Http(Box::new(error))
    }

    pub(crate) fn http_client(error: reqwest::Error) -> Self {
        Self::HttpClient(Box::new(error))
    }
}

/// A single detailed error object from a Tumblr API error response's `errors` array
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApiErrorDetail {
    /// Short human-readable summary of the error
    pub title: Option<String>,
    /// Tumblr-specific numeric error code
    pub code: Option<i64>,
    /// Longer human-readable explanation of the error
    pub detail: Option<String>,
    /// Finer-grained error code, sometimes present alongside `code`
    pub subcode: Option<String>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = CrabError::MissingConsumerKey;
        assert_eq!(err.to_string(), "Missing consumer key (API key)");

        let err = CrabError::RateLimit {
            retry_after: Some(60),
        };
        assert_eq!(
            err.to_string(),
            "Rate limit exceeded; retry after 60 seconds"
        );

        let err = CrabError::RateLimit { retry_after: None };
        assert_eq!(err.to_string(), "Rate limit exceeded");

        let err = CrabError::Api {
            status: 404,
            message: "Blog not found".to_string(),
            errors: Vec::new(),
        };
        assert_eq!(err.to_string(), "API error (status 404): Blog not found");
    }
}
