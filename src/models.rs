//! Data models for the Tumblr API

use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

/// Identifier for a Tumblr blog
///
/// Tumblr blogs can be identified by name, hostname, or UUID.
/// All three formats are interchangeable in the API.
///
/// # Examples
///
/// ```
/// use crabrave::models::BlogIdentifier;
///
/// let by_name = BlogIdentifier::from("staff");
/// let by_hostname = BlogIdentifier::Hostname("staff.tumblr.com".to_string());
/// let by_uuid = BlogIdentifier::Uuid("t:123456789".to_string());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BlogIdentifier {
    /// Blog name (e.g., "staff")
    Name(String),
    /// Blog hostname (e.g., "staff.tumblr.com")
    Hostname(String),
    /// Blog UUID (e.g., "t:123456789")
    Uuid(String),
}

impl BlogIdentifier {
    /// Returns the identifier as a string suitable for use in API requests
    pub fn as_str(&self) -> &str {
        match self {
            BlogIdentifier::Name(s) | BlogIdentifier::Hostname(s) | BlogIdentifier::Uuid(s) => s,
        }
    }
}

impl fmt::Display for BlogIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl From<String> for BlogIdentifier {
    fn from(s: String) -> Self {
        if s.starts_with("t:") {
            BlogIdentifier::Uuid(s)
        } else if s.contains('.') {
            BlogIdentifier::Hostname(s)
        } else {
            BlogIdentifier::Name(s)
        }
    }
}

impl From<&str> for BlogIdentifier {
    fn from(s: &str) -> Self {
        BlogIdentifier::from(s.to_string())
    }
}

/// The ID of a Tumblr post
///
/// Every method that takes a post ID accepts a `PostId`, a reference to one,
/// text, or a `u64`:
///
/// ```no_run
/// # async fn example(crab: crabrave::Crabrave) -> Result<(), crabrave::CrabError> {
/// let post = crab.blogs("staff").post(123456789).get().await?;
/// crab.users().like(&post.id, &post.reblog_key).await?;
/// # Ok(())
/// # }
/// ```
///
/// The ID is kept as text. Tumblr documents a separate "anonymous post ID" for
/// asks and submissions without saying that it is a number.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct PostId(String);

impl PostId {
    /// Returns the ID as text
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PostId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for PostId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<String> for PostId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl From<&String> for PostId {
    fn from(id: &String) -> Self {
        Self(id.clone())
    }
}

impl From<&str> for PostId {
    fn from(id: &str) -> Self {
        Self(id.to_string())
    }
}

// The only integer conversion: with a second one, the compiler could not pick
// a type for a literal such as `post(123)`.
impl From<u64> for PostId {
    fn from(id: u64) -> Self {
        Self(id.to_string())
    }
}

impl From<&PostId> for PostId {
    fn from(id: &PostId) -> Self {
        id.clone()
    }
}

impl From<PostId> for String {
    fn from(id: PostId) -> Self {
        id.0
    }
}

impl PartialEq<str> for PostId {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for PostId {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// Accepts a string or a number, because Tumblr sends both depending on the
/// endpoint.
impl<'de> Deserialize<'de> for PostId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PostIdVisitor;

        impl serde::de::Visitor<'_> for PostIdVisitor {
            type Value = PostId;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a post ID as a string or a whole number")
            }

            fn visit_u64<E>(self, id: u64) -> Result<PostId, E> {
                Ok(id.into())
            }

            fn visit_str<E>(self, id: &str) -> Result<PostId, E> {
                Ok(id.into())
            }

            fn visit_string<E>(self, id: String) -> Result<PostId, E> {
                Ok(id.into())
            }
        }

        deserializer.deserialize_any(PostIdVisitor)
    }
}

/// Information about a Tumblr blog
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Blog {
    /// Blog name (short name used in URLs)
    pub name: String,
    /// Blog title
    pub title: String,
    /// Blog description
    #[serde(default)]
    pub description: String,
    /// Blog URL
    pub url: String,
    /// Blog UUID
    pub uuid: String,
    /// Last update timestamp (Unix time)
    pub updated: i64,
    /// Total number of posts (from `posts` field)
    #[serde(default)]
    pub posts: u64,
    /// Total number of posts (from `total_posts` field, sometimes present)
    #[serde(default)]
    pub total_posts: u64,
    /// Whether the blog is NSFW
    #[serde(default)]
    pub is_nsfw: bool,
    /// Whether the blog can be followed
    #[serde(default)]
    pub can_be_followed: bool,
    /// Whether the user is following this blog
    #[serde(default)]
    pub followed: bool,

    // === Ask settings ===
    /// Whether the blog accepts asks
    #[serde(default)]
    pub ask: bool,
    /// Whether the blog accepts anonymous asks
    #[serde(default)]
    pub ask_anon: bool,
    /// Custom title for the ask page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask_page_title: Option<String>,
    /// Whether asks allow media attachments
    #[serde(default)]
    pub asks_allow_media: bool,

    // === Interaction settings ===
    /// Whether the blog allows chat
    #[serde(default)]
    pub can_chat: bool,
    /// Whether the user can send fan mail to this blog
    #[serde(default)]
    pub can_send_fan_mail: bool,
    /// Whether the blog can be subscribed to
    #[serde(default)]
    pub can_subscribe: bool,
    /// Whether the user is subscribed to this blog
    #[serde(default)]
    pub subscribed: bool,
    /// Whether the blog shares its likes publicly
    #[serde(default)]
    pub share_likes: bool,
    /// Whether the blog shares who it follows publicly
    #[serde(default)]
    pub share_following: bool,

    // === Avatar and theme ===
    /// Blog avatar in various sizes
    #[serde(default)]
    pub avatar: Vec<AvatarImage>,
    /// Blog theme configuration
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    /// Theme ID
    #[serde(default)]
    pub theme_id: u64,

    // === Premium features ===
    /// Tumblrmart accessories (badges, etc.)
    #[serde(default, deserialize_with = "crate::empty_object_as_none")]
    pub tumblrmart_accessories: Option<TumblrmartAccessories>,
    /// Whether the blog can show badges
    #[serde(default)]
    pub can_show_badges: bool,

    // === Other flags ===
    /// Whether the blog is blocked from primary
    #[serde(default)]
    pub is_blocked_from_primary: bool,
}

/// Avatar image at a specific size
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AvatarImage {
    /// Width in pixels
    pub width: u32,
    /// Height in pixels
    pub height: u32,
    /// URL to the avatar image
    pub url: String,
    /// Avatar accessories (hats, frames, etc.)
    #[serde(default)]
    pub accessories: Vec<serde_json::Value>,
}

/// Blog theme configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Theme {
    /// Avatar shape ("circle" or "square")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_shape: Option<String>,
    /// Background color (hex)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    /// Body font name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_font: Option<String>,
    /// Header bounds for cropping
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_bounds: Option<serde_json::Value>,
    /// Header image URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_image: Option<String>,
    /// Focused header image URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_image_focused: Option<String>,
    /// Header image poster URL (for video headers)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_image_poster: Option<String>,
    /// Scaled header image URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_image_scaled: Option<String>,
    /// Whether the header stretches to fill width
    #[serde(default)]
    pub header_stretch: bool,
    /// Link color (hex)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_color: Option<String>,
    /// Whether to show the avatar
    #[serde(default)]
    pub show_avatar: bool,
    /// Whether to show the description
    #[serde(default)]
    pub show_description: bool,
    /// Whether to show the header image
    #[serde(default)]
    pub show_header_image: bool,
    /// Whether to show the title
    #[serde(default)]
    pub show_title: bool,
    /// Title color (hex)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_color: Option<String>,
    /// Title font name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_font: Option<String>,
    /// Title font weight ("regular", "bold")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_font_weight: Option<String>,
    /// Full header width in pixels
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_full_width: Option<u32>,
    /// Full header height in pixels
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_full_height: Option<u32>,
    /// Focus width for header cropping
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_focus_width: Option<u32>,
    /// Focus height for header cropping
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_focus_height: Option<u32>,
}

/// Information about a Tumblr user
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct User {
    /// Username
    pub name: String,
    /// Number of posts the user has liked
    #[serde(default)]
    pub likes: u64,
    /// Number of blogs the user is following
    #[serde(default)]
    pub following: u64,
    /// Blogs owned by this user
    #[serde(default)]
    pub blogs: Vec<Blog>,
}

/// Pagination wrapper for API responses
///
/// A generic container for paginated results with optional total count and
/// next-page link. This type is provided for callers who want to build their
/// own pagination utilities; Tumblr's API does not return data shaped exactly
/// like this on any single endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Page<T> {
    /// Items in the current page
    pub items: Vec<T>,
    /// Total number of items (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// Link to the next page (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

impl<T> Page<T> {
    /// Creates a new page with the given items
    pub fn new(items: Vec<T>) -> Self {
        Self {
            items,
            total: None,
            next: None,
        }
    }

    /// Creates a new page with items and total count
    pub fn with_total(items: Vec<T>, total: u64) -> Self {
        Self {
            items,
            total: Some(total),
            next: None,
        }
    }

    /// Checks if there are more pages available
    pub fn has_next(&self) -> bool {
        self.next.is_some()
    }

    /// Returns the number of items in the current page
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Checks if the page is empty
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            total: None,
            next: None,
        }
    }
}

/// A single entry in a Tumblr `_links` map
///
/// Per Tumblr's API docs, a link's `type` is either "action" (typically a
/// paginated fetch, carrying `method` and `query_params` to reissue the
/// request) or "navigation" (a plain `href`). All fields are optional and
/// defaulted since the shape isn't validated beyond what individual
/// endpoints happen to populate.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Link {
    /// URL for the link, relative to the API base
    #[serde(default)]
    pub href: Option<String>,
    /// HTTP method to use when following the link ("action" links only)
    #[serde(default)]
    pub method: Option<String>,
    /// Link type: "action" or "navigation"
    #[serde(default, rename = "type")]
    pub link_type: Option<String>,
    /// Literal query parameters to reissue the request with ("action" links only)
    #[serde(default)]
    pub query_params: Option<serde_json::Value>,
}

impl Link {
    /// The link's query parameters as string pairs
    ///
    /// Read from `query_params`, or from `href` when that is missing or empty.
    /// Only scalar values (strings, numbers, booleans) are kept, because a
    /// query string has no standard form for nested ones.
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        match &self.query_params {
            Some(serde_json::Value::Object(params)) if !params.is_empty() => params
                .iter()
                .filter_map(|(key, value)| {
                    let value = match value {
                        serde_json::Value::String(s) => s.clone(),
                        serde_json::Value::Number(n) => n.to_string(),
                        serde_json::Value::Bool(b) => b.to_string(),
                        _ => return None,
                    };
                    Some((key.clone(), value))
                })
                .collect(),
            _ => self.href_query_pairs(),
        }
    }

    fn href_query_pairs(&self) -> Vec<(String, String)> {
        let href = self.href.as_deref().unwrap_or_default();
        let without_fragment = href.split('#').next().unwrap_or_default();
        let query = without_fragment
            .split_once('?')
            .map_or("", |(_, query)| query);
        url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect()
    }
}

/// Wire pagination cursors for list responses (Tumblr's `_links`)
///
/// Pass `next` to the `next_page` method of the builder that made the request
/// to fetch the following page.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Links {
    /// Link to the next page, if any
    #[serde(default)]
    pub next: Option<Link>,
    /// Link to the previous page, if any
    ///
    /// Tumblr's docs use "previous" but some responses use "prev"; both are
    /// accepted.
    #[serde(default, alias = "previous")]
    pub prev: Option<Link>,
}

/// Tumblrmart accessories (badges, checkmarks, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TumblrmartAccessories {
    /// List of badges the blog has
    #[serde(default)]
    pub badges: Vec<Badge>,
    /// Number of blue checkmarks purchased
    #[serde(default)]
    pub blue_checkmark_count: u8,
}

/// A Tumblrmart badge
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Badge {
    /// Badge product group identifier (e.g., "blue-checkmark")
    pub product_group: String,
    /// Badge image URLs at various sizes
    #[serde(default)]
    pub urls: Vec<String>,
    /// URL to purchase more of this badge
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_url: Option<String>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_blog_identifier_from_name() {
        let id = BlogIdentifier::from("staff");
        assert_eq!(id, BlogIdentifier::Name("staff".to_string()));
        assert_eq!(id.as_str(), "staff");
    }

    #[test]
    fn test_blog_identifier_from_hostname() {
        let id = BlogIdentifier::from("staff.tumblr.com");
        assert_eq!(id, BlogIdentifier::Hostname("staff.tumblr.com".to_string()));
        assert_eq!(id.as_str(), "staff.tumblr.com");
    }

    #[test]
    fn test_blog_identifier_from_uuid() {
        let id = BlogIdentifier::from("t:123456789");
        assert_eq!(id, BlogIdentifier::Uuid("t:123456789".to_string()));
        assert_eq!(id.as_str(), "t:123456789");
    }

    #[test]
    fn test_blog_identifier_display() {
        let id = BlogIdentifier::Name("staff".to_string());
        assert_eq!(format!("{}", id), "staff");
    }

    #[test]
    fn test_page_creation() {
        let page = Page::new(vec![1, 2, 3]);
        assert_eq!(page.len(), 3);
        assert!(!page.has_next());
    }

    #[test]
    fn test_page_with_total() {
        let page = Page::with_total(vec![1, 2, 3], 100);
        assert_eq!(page.total, Some(100));
    }

    #[test]
    fn test_page_has_next() {
        let mut page = Page::new(vec![1, 2, 3]);
        assert!(!page.has_next());

        page.next = Some("next_url".to_string());
        assert!(page.has_next());
    }

    #[test]
    fn test_page_is_empty() {
        let empty_page: Page<i32> = Page::default();
        assert!(empty_page.is_empty());

        let page = Page::new(vec![1]);
        assert!(!page.is_empty());
    }

    #[test]
    fn test_link_query_pairs_flattens_scalars() {
        let link = Link {
            href: Some("/v2/user/likes?before=123".to_string()),
            method: Some("GET".to_string()),
            link_type: Some("action".to_string()),
            query_params: Some(serde_json::json!({
                "before": "123",
                "limit": 20,
                "npf": true,
            })),
        };

        let mut pairs = link.query_pairs();
        pairs.sort();
        assert_eq!(
            pairs,
            vec![
                ("before".to_string(), "123".to_string()),
                ("limit".to_string(), "20".to_string()),
                ("npf".to_string(), "true".to_string()),
            ]
        );
    }

    #[test]
    fn test_link_query_pairs_skips_non_scalar_values() {
        let link = Link {
            query_params: Some(serde_json::json!({
                "before": "123",
                "nested": {"a": 1},
                "array": [1, 2, 3],
            })),
            ..Default::default()
        };

        assert_eq!(
            link.query_pairs(),
            vec![("before".to_string(), "123".to_string())]
        );
    }

    #[test]
    fn test_link_query_pairs_none_when_no_query_params() {
        let link = Link::default();
        assert!(link.query_pairs().is_empty());
    }
}
