//! Requesting the next page of a list with the link from the previous response

use crate::models::Link;
use crate::{CrabError, CrabResult, Crabrave};

/// The query parameters of the link given to a builder's `next_page`, if any
#[derive(Debug, Clone, Default)]
pub(crate) struct NextPage(Option<Vec<(String, String)>>);

impl From<&Link> for NextPage {
    fn from(link: &Link) -> Self {
        let mut pairs = link.query_pairs();
        // The client adds its own key, and Tumblr's links can repeat the
        // parameters of the request they came from.
        pairs.retain(|(key, _)| key != "api_key");
        Self(Some(pairs))
    }
}

impl Crabrave {
    /// Sends a list request, letting the parameters of `next` replace those
    /// of the same name in `query`
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::InvalidParameter`] if the link has no parameters.
    /// Sending the request anyway would return the first page again, and a
    /// caller looping over pages would never finish.
    pub(crate) async fn get_page<T, Q>(
        &self,
        path: &str,
        query: &Q,
        next: NextPage,
    ) -> CrabResult<T>
    where
        T: serde::de::DeserializeOwned,
        Q: serde::Serialize,
    {
        let Some(next) = next.0 else {
            return self.get_with_query(path, query).await;
        };
        if next.is_empty() {
            return Err(CrabError::InvalidParameter(
                "the link passed to next_page has no query parameters".to_string(),
            ));
        }

        let invalid = |e: &dyn std::fmt::Display| CrabError::InvalidParameter(e.to_string());
        let query = serde_urlencoded::to_string(query).map_err(|e| invalid(&e))?;
        let mut pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .filter(|(key, _)| !next.iter().any(|(replaced, _)| replaced == key))
            .collect();
        pairs.extend(next);
        self.get_with_query(path, &pairs).await
    }
}
