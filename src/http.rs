//! HTTP client settings shared by the API client and the OAuth flow

use crate::{CrabError, CrabResult, DEFAULT_USER_AGENT};
use reqwest::header::HeaderValue;
use std::time::Duration;

#[derive(Default)]
pub(crate) struct HttpSettings {
    pub(crate) user_agent: Option<String>,
    pub(crate) timeout: Option<Duration>,
    pub(crate) connect_timeout: Option<Duration>,
    pub(crate) read_timeout: Option<Duration>,
    pub(crate) proxy: Option<String>,
}

impl HttpSettings {
    pub(crate) fn client_builder(&self) -> CrabResult<reqwest::ClientBuilder> {
        let user_agent = self.user_agent.as_deref().unwrap_or(DEFAULT_USER_AGENT);
        let user_agent =
            HeaderValue::from_str(user_agent).map_err(|_| CrabError::InvalidUserAgent)?;

        let mut builder = reqwest::Client::builder().user_agent(user_agent);
        if let Some(timeout) = self.timeout {
            builder = builder.timeout(timeout);
        }
        if let Some(timeout) = self.connect_timeout {
            builder = builder.connect_timeout(timeout);
        }
        if let Some(timeout) = self.read_timeout {
            builder = builder.read_timeout(timeout);
        }
        if let Some(proxy) = &self.proxy {
            builder = builder.proxy(reqwest::Proxy::all(proxy).map_err(CrabError::http_client)?);
        }

        Ok(builder)
    }
}
