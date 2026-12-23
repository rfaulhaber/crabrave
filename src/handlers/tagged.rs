//! Tagged posts API endpoints

use crate::{CrabResult, Crabrave, handlers::blog::Post};
use serde::{Deserialize, Serialize};

/// Query parameters for tagged posts
#[derive(Debug, Clone, Serialize)]
struct TaggedQuery {
    /// The tag to search for (required)
    tag: String,

    /// Maximum number of posts to return (API max: 20, default: 20)
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,

    /// Return posts before this timestamp (Unix time)
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<i64>,

    /// Return posts in NPF format
    #[serde(skip_serializing_if = "Option::is_none")]
    npf: Option<bool>,
}

/// Builder for searching public posts by tag
///
/// Made by [`Crabrave::tagged`].
///
/// Posts are always returned in NPF (Neue Post Format) with structured content blocks.
///
/// # Example
///
/// ```no_run
/// use crabrave::Crabrave;
///
/// # async fn example() -> Result<(), crabrave::CrabError> {
/// let crab = Crabrave::builder()
///     .consumer_key("key")
///     .build()?;
///
/// // Search for posts tagged with "photography"
/// let posts = crab.tagged("photography").limit(20).send().await?;
/// for post in posts.posts {
///     println!("Post: {} from {}", post.id, post.blog_name);
/// }
/// # Ok(())
/// # }
/// ```
pub struct TaggedBuilder {
    client: Crabrave,
    query: TaggedQuery,
}

impl TaggedBuilder {
    pub(crate) fn new(client: Crabrave, tag: String) -> Self {
        Self {
            client,
            query: TaggedQuery {
                tag,
                limit: None,
                before: None,
                npf: None,
            },
        }
    }

    /// Sets the number of posts to return (max 20, default 20)
    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    /// Returns posts before this timestamp (Unix time)
    pub fn before(mut self, timestamp: i64) -> Self {
        self.query.before = Some(timestamp);
        self
    }

    /// Sends the request and returns the tagged posts in NPF format
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Network request fails
    /// - API returns an error
    /// - Response cannot be parsed
    pub async fn send(mut self) -> CrabResult<TaggedResponse> {
        // Always request NPF format
        self.query.npf = Some(true);
        // for this endpoint the Tumblr API does not return response.posts like it does for other endpoints
        let posts: Vec<Post> = self.client.get_with_query("tagged", &self.query).await?;

        Ok(TaggedResponse { posts })
    }
}

/// Response from the tagged endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TaggedResponse {
    /// List of posts matching the tag
    pub posts: Vec<Post>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_tagged_builder() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let builder = TaggedBuilder::new(client, "photography".to_string())
            .limit(10)
            .before(1234567890);

        assert_eq!(builder.query.tag, "photography");
        assert_eq!(builder.query.limit, Some(10));
        assert_eq!(builder.query.before, Some(1234567890));
    }

    #[test]
    fn test_tagged_builder_defaults() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let builder = TaggedBuilder::new(client, "art".to_string());

        assert_eq!(builder.query.tag, "art");
        assert!(builder.query.limit.is_none());
        assert!(builder.query.before.is_none());
    }
}
