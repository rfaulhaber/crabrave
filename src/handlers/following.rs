//! Following is its own module as the list can be retrieved relative to a blog or a user. They return the same information.

use crate::path::api_path;
use crate::{Blog, BlogIdentifier, CrabResult, Crabrave};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Default)]
pub(crate) struct FollowingQuery {
    /// Maximum number of blogs to return (API max: 20, default: 20)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,

    /// Blog offset for pagination
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
}

/// Builder for querying the blogs a user or blog follows
pub struct FollowingBuilder {
    client: Crabrave,
    query: FollowingQuery,
    blog: Option<BlogIdentifier>,
}

impl FollowingBuilder {
    pub(crate) fn user(client: Crabrave) -> Self {
        Self {
            client,
            query: FollowingQuery::default(),
            blog: None,
        }
    }

    pub(crate) fn blog(client: Crabrave, name: impl Into<BlogIdentifier>) -> Self {
        Self {
            client,
            query: FollowingQuery::default(),
            blog: Some(name.into()),
        }
    }

    /// Sets the number of blogs to return (max 20, default 20)
    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    /// Sets the blog offset for pagination
    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Sends the request and returns the followed blogs
    ///
    /// # Errors
    ///
    /// Returns an error if the network request fails or the API returns an error.
    pub async fn send(self) -> CrabResult<FollowingResponse> {
        match self.blog {
            Some(id) => {
                self.client
                    .get_with_query(&api_path(&["blog", id.as_str(), "following"])?, &self.query)
                    .await
            }
            None => {
                self.client
                    .get_with_query("user/following", &self.query)
                    .await
            }
        }
    }
}

/// Response from the following endpoints
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct FollowingResponse {
    /// Followed blogs
    pub blogs: Vec<Blog>,
    /// Total number of followed blogs
    pub total_blogs: u64,
    /// Pagination cursors
    #[serde(rename = "_links", default)]
    pub links: Option<crate::models::Links>,
}
