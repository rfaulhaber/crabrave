//! Neue Post Format (NPF) types
//!
//! NPF is Tumblr's modern content representation system that uses structured content blocks
//! instead of legacy post types. It provides a flexible way to create rich, mixed-media posts.
//!
//! See [this](https://www.tumblr.com/docs/npf) for Tumblr's NPF specification.

use serde::{Deserialize, Deserializer, Serialize};

/// A content block in the NPF format
///
/// Content blocks are the building pieces of NPF posts.
///
/// `Deserialize` is implemented by hand rather than derived: serde's
/// per-variant `#[serde(untagged)]` (needed so `Unknown` can capture the raw
/// JSON) treats a deserialization failure inside a *recognized* variant the
/// same as an unrecognized tag and silently falls back to `Unknown`, which
/// would mask malformed payloads for known block types instead of erroring.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum ContentBlock {
    /// Text content block
    Text {
        /// The text content
        text: String,
        /// Optional subtype (heading1, heading2, indented, quote, ordered-list-item, unordered-list-item, chat, quirky)
        #[serde(skip_serializing_if = "Option::is_none")]
        subtype: Option<String>,
        /// Optional inline formatting
        #[serde(skip_serializing_if = "Option::is_none")]
        formatting: Option<Vec<InlineFormat>>,
        /// Indentation level, from 0 to 7.
        ///
        /// Only meaningful for the `ordered-list-item`, `unordered-list-item`,
        /// and `indented` subtypes.
        #[serde(skip_serializing_if = "Option::is_none")]
        indent_level: Option<u8>,
    },
    /// Image content block
    Image {
        /// Media objects for this image
        media: Vec<MediaObject>,
        /// Optional alt text
        #[serde(skip_serializing_if = "Option::is_none")]
        alt_text: Option<String>,
        /// Optional caption
        #[serde(skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        /// Optional attribution for the image source
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_attribution"
        )]
        attribution: Option<Attribution>,
        /// Extracted colors from the image, keyed `c0`, `c1`, … `c9`, with
        /// 3- or 6-character RGB hex strings as values.
        #[serde(skip_serializing_if = "Option::is_none")]
        colors: Option<std::collections::HashMap<String, String>>,
        /// Identifier for the GIF search result this image came from.
        #[serde(skip_serializing_if = "Option::is_none")]
        feedback_token: Option<String>,
        /// Poster/thumbnail media object for the image.
        ///
        /// The NPF spec's property table lists this as a single Media Object
        /// sibling of `media`, but its worked example instead nests a
        /// `poster` inside a `media[i]` entry; this models the table shape
        /// and tolerates the API sending either a single object or an array
        /// on the wire, the same as [`ContentBlock::Video`]'s `media` field.
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_media_object_lenient"
        )]
        poster: Option<Box<MediaObject>>,
        /// EXIF metadata from the original image.
        ///
        /// Not in the NPF spec; the API sends it on the block, next to `media`.
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "crate::empty_object_as_none"
        )]
        exif: Option<Box<MediaExif>>,
    },
    /// Link content block
    Link {
        /// The URL to link to
        url: String,
        /// Optional display text
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Optional description
        #[serde(skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        /// Optional poster/thumbnail images
        #[serde(skip_serializing_if = "Option::is_none")]
        poster: Option<Vec<MediaObject>>,
        /// Content author, auto-populated from OpenGraph data when the block
        /// is created with only a `url`.
        ///
        /// Populated values are capped at 140 characters in that path.
        #[serde(skip_serializing_if = "Option::is_none")]
        author: Option<String>,
        /// Name of the site the link points to, auto-populated from
        /// OpenGraph data when the block is created with only a `url`.
        ///
        /// Populated values are capped at 140 characters in that path.
        #[serde(skip_serializing_if = "Option::is_none")]
        site_name: Option<String>,
    },
    /// Audio content block
    Audio {
        /// Media objects for this audio (used for Tumblr-hosted audio)
        #[serde(skip_serializing_if = "Option::is_none")]
        media: Option<Box<MediaObject>>,
        /// External audio URL (used for external providers like Spotify, Soundcloud)
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// Audio provider (tumblr, spotify, soundcloud, bandcamp, etc.)
        #[serde(skip_serializing_if = "Option::is_none")]
        provider: Option<String>,
        /// Optional artist name
        #[serde(skip_serializing_if = "Option::is_none")]
        artist: Option<String>,
        /// Optional album name
        #[serde(skip_serializing_if = "Option::is_none")]
        album: Option<String>,
        /// Optional track title
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Optional embed HTML for external providers
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_string_or_false"
        )]
        embed_html: Option<String>,
        /// Optional embed URL for external providers
        #[serde(skip_serializing_if = "Option::is_none")]
        embed_url: Option<String>,
        /// Optional poster/thumbnail images
        #[serde(skip_serializing_if = "Option::is_none")]
        poster: Option<Vec<MediaObject>>,
        /// Optional attribution for the audio source
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_attribution"
        )]
        attribution: Option<Attribution>,
        /// Optional metadata from the provider
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<AudioMetadata>,
    },
    /// Video content block
    Video {
        /// Media object for this video (used for Tumblr-hosted video)
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_media_object_lenient"
        )]
        media: Option<Box<MediaObject>>,
        /// External video URL (used for external providers like YouTube, Vimeo)
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// Video provider (tumblr, youtube, vimeo, etc.)
        #[serde(skip_serializing_if = "Option::is_none")]
        provider: Option<String>,
        /// Optional embed HTML for external providers
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_string_or_false"
        )]
        embed_html: Option<String>,
        /// Optional embed iframe for external providers
        #[serde(skip_serializing_if = "Option::is_none")]
        embed_iframe: Option<EmbedIframe>,
        /// Optional embed URL for external providers
        #[serde(skip_serializing_if = "Option::is_none")]
        embed_url: Option<String>,
        /// Optional poster/thumbnail images
        #[serde(skip_serializing_if = "Option::is_none")]
        poster: Option<Vec<MediaObject>>,
        /// Optional attribution for the video source
        #[serde(
            skip_serializing_if = "Option::is_none",
            default,
            deserialize_with = "deserialize_attribution"
        )]
        attribution: Option<Attribution>,
        /// Whether the video can autoplay on cellular connections
        #[serde(skip_serializing_if = "Option::is_none")]
        can_autoplay_on_cellular: Option<bool>,
        /// Video duration in milliseconds
        #[serde(skip_serializing_if = "Option::is_none")]
        duration: Option<f64>,
        /// Optional metadata from the provider
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<VideoMetadata>,
    },
    /// Paywall content block for premium content
    Paywall {
        /// Paywall subtype
        #[serde(skip_serializing_if = "Option::is_none")]
        subtype: Option<PaywallSubtype>,
        /// URL for the paywall CTA
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// Text for the paywall CTA
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        /// Whether the paywall is for supporters only
        #[serde(skip_serializing_if = "Option::is_none")]
        is_visible: Option<bool>,
        /// The CTA title that appears above the main text.
        ///
        /// Required by the spec for the `cta` and `disabled` subtypes; absent
        /// otherwise, hence `Option` here.
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Divider color as a hex string (e.g. `#eeeeee`).
        ///
        /// Only applicable to the `divider` subtype.
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
    /// Poll content block
    Poll {
        /// Unique client-side identifier for this poll
        client_id: String,
        /// The poll question
        question: String,
        /// Available answers
        answers: Vec<PollAnswer>,
        /// Poll settings (voting rules, expiration, etc.)
        #[serde(skip_serializing_if = "Option::is_none")]
        settings: Option<PollSettings>,
        /// When the poll was created (human-readable)
        #[serde(skip_serializing_if = "Option::is_none")]
        created_at: Option<String>,
        /// When the poll was created (Unix timestamp)
        #[serde(skip_serializing_if = "Option::is_none")]
        timestamp: Option<i64>,
    },
    /// Catch-all preserving the original JSON of unrecognized content block types.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the captured value unchanged on serialization.
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

/// Inline formatting for text blocks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlineFormat {
    /// Start position in the text (inclusive)
    pub start: usize,
    /// End position in the text (exclusive)
    pub end: usize,
    /// Format type (bold, italic, strikethrough, small, link, mention, color)
    #[serde(rename = "type")]
    pub format_type: String,
    /// Optional URL (for link format type)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Optional blog reference (for mention format type)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<BlogReference>,
    /// Optional hex color (for color format type)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hex: Option<String>,
}

/// Reference to a blog (for mentions)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlogReference {
    /// Blog UUID
    pub uuid: String,
    /// Blog name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Blog URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Media object for images, videos, and audio
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaObject {
    /// Media URL (empty string when uploading new media)
    #[serde(default)]
    pub url: String,
    /// Media type (image/jpg, video/mp4, etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "type")]
    pub media_type: Option<String>,
    /// Unique media key identifier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_key: Option<String>,
    /// Identifier for linking to multipart upload data
    ///
    /// When uploading media, this identifier is used as the field name in the
    /// multipart/form-data request. Leave empty when referencing existing media by URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    /// Width in pixels
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Height in pixels
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Whether the original dimensions are missing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_dimensions_missing: Option<bool>,
    /// Whether this is a cropped version
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cropped: Option<bool>,
    /// Whether the media has original dimensions available
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_original_dimensions: Option<bool>,
    /// Extracted colors from the image (c0, c1, c2, c3, c4 as hex strings)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<MediaColors>,
}

/// Extracted color palette from an image
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaColors {
    /// Primary color (hex without #)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c0: Option<String>,
    /// Secondary color (hex without #)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c1: Option<String>,
    /// Tertiary color (hex without #)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c2: Option<String>,
    /// Quaternary color (hex without #)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c3: Option<String>,
    /// Quinary color (hex without #)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c4: Option<String>,
}

/// EXIF metadata from an image
///
/// Only `Time` has been observed live, as a string. Numbers are accepted for
/// every field and kept as strings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaExif {
    /// Timestamp when the photo was taken (Unix timestamp as string)
    #[serde(
        rename = "Time",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub time: Option<String>,
    /// Camera make
    #[serde(
        rename = "Make",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub make: Option<String>,
    /// Camera model
    #[serde(
        rename = "Model",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub model: Option<String>,
    /// Focal length
    #[serde(
        rename = "FocalLength",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub focal_length: Option<String>,
    /// Aperture value
    #[serde(
        rename = "Aperture",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub aperture: Option<String>,
    /// Exposure time
    #[serde(
        rename = "Exposure",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub exposure: Option<String>,
    /// ISO speed
    #[serde(
        rename = "ISO",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub iso: Option<String>,
}

/// Attribution for content sources
///
/// `Deserialize` is implemented by hand; see the note on [`ContentBlock`] for why
/// the `Unknown` catch-all can't be a plain derived `#[serde(untagged)]` variant.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Attribution {
    /// Attribution to another post
    Post {
        /// URL of the source post
        url: String,
        /// Post data
        #[serde(skip_serializing_if = "Option::is_none")]
        post: Option<AttributionPost>,
        /// Blog data
        #[serde(skip_serializing_if = "Option::is_none")]
        blog: Option<AttributionBlog>,
    },
    /// Attribution to a link/website
    Link {
        /// URL of the source
        url: String,
    },
    /// Attribution to a blog
    Blog {
        /// Blog data
        #[serde(skip_serializing_if = "Option::is_none")]
        blog: Option<AttributionBlog>,
        /// URL of the blog.
        ///
        /// Present in the spec's worked example but absent from its own
        /// property table, so presence is not guaranteed.
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// Attribution to an app
    App {
        /// URL of the app
        url: String,
        /// App name
        #[serde(skip_serializing_if = "Option::is_none")]
        app_name: Option<String>,
        /// App display text
        #[serde(skip_serializing_if = "Option::is_none")]
        display_text: Option<String>,
        /// App logo (boxed to reduce enum size)
        #[serde(skip_serializing_if = "Option::is_none")]
        logo: Option<Box<MediaObject>>,
    },
    /// Catch-all preserving the original JSON of unrecognized attribution types.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the captured value unchanged on serialization.
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

/// Post data for attribution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributionPost {
    /// Post ID
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::deserialize_opt_string_or_number"
    )]
    pub id: Option<String>,
}

/// Blog data for attribution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributionBlog {
    /// Blog UUID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    /// Blog name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Blog URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Audio metadata from external providers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMetadata {
    /// Track ID from the provider
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_metadata_id"
    )]
    pub id: Option<String>,
}

/// Video metadata from external providers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMetadata {
    /// Video ID from the provider
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_metadata_id"
    )]
    pub id: Option<String>,
}

/// Embed iframe configuration for video embeds
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbedIframe {
    /// URL for the iframe src
    pub url: String,
    /// Width of the iframe
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Height of the iframe
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}

/// Paywall subtype for premium content blocks
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum PaywallSubtype {
    /// Call-to-action paywall
    Cta,
    /// Divider paywall (content below is hidden)
    Divider,
    /// Disabled paywall
    Disabled,
    /// Catch-all preserving the value of unrecognized paywall subtypes.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the value unchanged on serialization.
    #[serde(untagged)]
    Unknown(String),
}

/// A single answer option in a poll
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollAnswer {
    /// Unique client-side identifier for this answer
    pub client_id: String,
    /// Display text for this answer
    pub answer_text: String,
}

/// Settings controlling poll behavior
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollSettings {
    /// Whether voters can select multiple answers
    #[serde(default)]
    pub multiple_choice: bool,
    /// Close status (e.g., "closed-after", "open")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close_status: Option<String>,
    /// Seconds after creation when the poll expires
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expire_after: Option<u64>,
    /// Source platform (e.g., "tumblr")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Layout information for NPF posts
///
/// Layouts control how content blocks are arranged visually.
///
/// `Deserialize` is implemented by hand; see the note on [`ContentBlock`] for why
/// the `Unknown` catch-all can't be a plain derived `#[serde(untagged)]` variant.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum LayoutBlock {
    /// Rows layout - arrange blocks in rows
    Rows {
        /// Display configuration
        display: Vec<DisplayBlock>,
        /// Index after which to truncate (for "read more" functionality).
        ///
        /// Per the NPF spec this may be `-1` when the read-more should come
        /// before all blocks, so it is signed rather than `usize`.
        #[serde(skip_serializing_if = "Option::is_none")]
        truncate_after: Option<i64>,
    },
    /// Ask layout - for ask/answer posts
    Ask {
        /// Content block indices that form the ask
        blocks: Vec<usize>,
        /// Attribution for who sent the ask
        #[serde(skip_serializing_if = "Option::is_none")]
        attribution: Option<AskAttribution>,
    },
    /// Condensed layout - deprecated, replaced by [`LayoutBlock::Rows`]'s
    /// `truncate_after`.
    ///
    /// Per the NPF spec, a post created with this layout has it ignored by
    /// the backend; it's modeled here only so existing posts that still carry
    /// one round-trip through fetch/modify/edit without loss. `truncate_after`
    /// and `blocks` are mutually exclusive in the spec's own docs (one implies
    /// the other is absent), but both are `Option` here to tolerate whatever
    /// shape the API actually returns.
    Condensed {
        /// Index after which to truncate.
        #[serde(skip_serializing_if = "Option::is_none")]
        truncate_after: Option<i64>,
        /// Content block indices covered by this layout, sequential from 0.
        #[serde(skip_serializing_if = "Option::is_none")]
        blocks: Option<Vec<usize>>,
    },
    /// Catch-all preserving the original JSON of unrecognized layout types.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the captured value unchanged on serialization.
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

/// Display block within a layout
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayBlock {
    /// Indices of the content blocks to display in this row
    pub blocks: Vec<usize>,
    /// Display mode for the blocks in this row
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<DisplayMode>,
}

/// Display mode for blocks in a row
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayMode {
    /// Mode type (weighted, carousel)
    #[serde(rename = "type")]
    pub mode_type: String,
}

/// Attribution for ask layouts
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskAttribution {
    /// Type of attribution (blog or anonymous)
    #[serde(rename = "type")]
    pub attribution_type: String,
    /// URL of the asking blog (for blog attribution)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Blog information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<AttributionBlog>,
}

impl ContentBlock {
    /// Creates a simple text content block
    pub fn text(text: impl Into<String>) -> Self {
        ContentBlock::Text {
            text: text.into(),
            subtype: None,
            formatting: None,
            indent_level: None,
        }
    }

    /// Creates a post heading, a text block with the `heading1` subtype
    pub fn heading(text: impl Into<String>) -> Self {
        ContentBlock::Text {
            text: text.into(),
            subtype: Some("heading1".to_string()),
            formatting: None,
            indent_level: None,
        }
    }

    /// Creates a section subheading, a text block with the `heading2` subtype
    pub fn subheading(text: impl Into<String>) -> Self {
        ContentBlock::Text {
            text: text.into(),
            subtype: Some("heading2".to_string()),
            formatting: None,
            indent_level: None,
        }
    }

    /// Creates a link content block
    pub fn link(url: impl Into<String>) -> Self {
        ContentBlock::Link {
            url: url.into(),
            title: None,
            description: None,
            poster: None,
            author: None,
            site_name: None,
        }
    }

    /// Creates an image content block from a URL
    pub fn image(url: impl Into<String>) -> Self {
        ContentBlock::Image {
            media: vec![MediaObject {
                url: url.into(),
                media_type: None,
                media_key: None,
                identifier: None,
                width: None,
                height: None,
                original_dimensions_missing: None,
                cropped: None,
                has_original_dimensions: None,
                colors: None,
            }],
            alt_text: None,
            caption: None,
            attribution: None,
            colors: None,
            feedback_token: None,
            poster: None,
            exif: None,
        }
    }

    /// Creates an audio content block from a URL, for external providers.
    ///
    /// Per the NPF spec, `provider` must always be present alongside either
    /// `media` or `url`; the spec's property table marks `provider` optional,
    /// but that contradicts its own prose and is not a safe contract to
    /// build against. Use `"tumblr"` for native audio, or the name of a
    /// trusted third-party provider (Spotify, SoundCloud, Bandcamp, etc.).
    pub fn audio(url: impl Into<String>, provider: impl Into<String>) -> Self {
        ContentBlock::Audio {
            media: None,
            url: Some(url.into()),
            provider: Some(provider.into()),
            artist: None,
            album: None,
            title: None,
            embed_html: None,
            embed_url: None,
            poster: None,
            attribution: None,
            metadata: None,
        }
    }

    /// Creates a video content block from a URL, for external providers.
    ///
    /// `provider` names the trusted third party that hosts the video, such as
    /// `"youtube"` or `"vimeo"`. Tumblr assumes a block without one is native
    /// Tumblr video. To upload a video, use
    /// [`add_video`](crate::handlers::posts::CreatePostBuilder::add_video).
    pub fn video(url: impl Into<String>, provider: impl Into<String>) -> Self {
        ContentBlock::Video {
            media: None,
            url: Some(url.into()),
            provider: Some(provider.into()),
            embed_html: None,
            embed_iframe: None,
            embed_url: None,
            poster: None,
            attribution: None,
            can_autoplay_on_cellular: None,
            duration: None,
            metadata: None,
        }
    }
}

/// Manual `Deserialize` for [`ContentBlock`].
///
/// A plain derive can't give `Unknown` both properties it needs: capturing the
/// raw JSON of an unrecognized `type` tag *and* still erroring out on a
/// recognized tag with a malformed payload. Marking `Unknown` as the derive's
/// per-variant `#[serde(untagged)]` gets the former by treating literally any
/// failure among the tagged variants as "fall through to `Unknown`" — including
/// a missing required field on a known block type. Deserializing first into
/// `Tagged` (a private mirror of `ContentBlock` using the classic
/// `#[serde(other)]` catch-all) keeps tag matching and payload validation
/// separate: an unrecognized tag lands in `Tagged::Unknown`, but a recognized
/// tag with a bad payload fails inside `serde_json::from_value` and propagates
/// as a real error.
impl<'de> Deserialize<'de> for ContentBlock {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "lowercase")]
        enum Tagged {
            Text {
                text: String,
                subtype: Option<String>,
                formatting: Option<Vec<InlineFormat>>,
                indent_level: Option<u8>,
            },
            Image {
                media: Vec<MediaObject>,
                alt_text: Option<String>,
                caption: Option<String>,
                #[serde(default, deserialize_with = "deserialize_attribution")]
                attribution: Option<Attribution>,
                colors: Option<std::collections::HashMap<String, String>>,
                feedback_token: Option<String>,
                #[serde(default, deserialize_with = "deserialize_media_object_lenient")]
                poster: Option<Box<MediaObject>>,
                #[serde(default, deserialize_with = "crate::empty_object_as_none")]
                exif: Option<Box<MediaExif>>,
            },
            Link {
                url: String,
                title: Option<String>,
                description: Option<String>,
                poster: Option<Vec<MediaObject>>,
                author: Option<String>,
                site_name: Option<String>,
            },
            Audio {
                media: Option<Box<MediaObject>>,
                url: Option<String>,
                provider: Option<String>,
                artist: Option<String>,
                album: Option<String>,
                title: Option<String>,
                #[serde(default, deserialize_with = "deserialize_string_or_false")]
                embed_html: Option<String>,
                embed_url: Option<String>,
                poster: Option<Vec<MediaObject>>,
                #[serde(default, deserialize_with = "deserialize_attribution")]
                attribution: Option<Attribution>,
                metadata: Option<AudioMetadata>,
            },
            Video {
                #[serde(default, deserialize_with = "deserialize_media_object_lenient")]
                media: Option<Box<MediaObject>>,
                url: Option<String>,
                provider: Option<String>,
                #[serde(default, deserialize_with = "deserialize_string_or_false")]
                embed_html: Option<String>,
                embed_iframe: Option<EmbedIframe>,
                embed_url: Option<String>,
                poster: Option<Vec<MediaObject>>,
                #[serde(default, deserialize_with = "deserialize_attribution")]
                attribution: Option<Attribution>,
                can_autoplay_on_cellular: Option<bool>,
                duration: Option<f64>,
                metadata: Option<VideoMetadata>,
            },
            Paywall {
                subtype: Option<PaywallSubtype>,
                url: Option<String>,
                text: Option<String>,
                is_visible: Option<bool>,
                title: Option<String>,
                color: Option<String>,
            },
            Poll {
                client_id: String,
                question: String,
                answers: Vec<PollAnswer>,
                settings: Option<PollSettings>,
                created_at: Option<String>,
                timestamp: Option<i64>,
            },
            #[serde(other)]
            Unknown,
        }

        let value = serde_json::Value::deserialize(deserializer)?;
        let tagged: Tagged =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(match tagged {
            Tagged::Text {
                text,
                subtype,
                formatting,
                indent_level,
            } => ContentBlock::Text {
                text,
                subtype,
                formatting,
                indent_level,
            },
            Tagged::Image {
                media,
                alt_text,
                caption,
                attribution,
                colors,
                feedback_token,
                poster,
                exif,
            } => ContentBlock::Image {
                media,
                alt_text,
                caption,
                attribution,
                colors,
                feedback_token,
                poster,
                exif,
            },
            Tagged::Link {
                url,
                title,
                description,
                poster,
                author,
                site_name,
            } => ContentBlock::Link {
                url,
                title,
                description,
                poster,
                author,
                site_name,
            },
            Tagged::Audio {
                media,
                url,
                provider,
                artist,
                album,
                title,
                embed_html,
                embed_url,
                poster,
                attribution,
                metadata,
            } => ContentBlock::Audio {
                media,
                url,
                provider,
                artist,
                album,
                title,
                embed_html,
                embed_url,
                poster,
                attribution,
                metadata,
            },
            Tagged::Video {
                media,
                url,
                provider,
                embed_html,
                embed_iframe,
                embed_url,
                poster,
                attribution,
                can_autoplay_on_cellular,
                duration,
                metadata,
            } => ContentBlock::Video {
                media,
                url,
                provider,
                embed_html,
                embed_iframe,
                embed_url,
                poster,
                attribution,
                can_autoplay_on_cellular,
                duration,
                metadata,
            },
            Tagged::Paywall {
                subtype,
                url,
                text,
                is_visible,
                title,
                color,
            } => ContentBlock::Paywall {
                subtype,
                url,
                text,
                is_visible,
                title,
                color,
            },
            Tagged::Poll {
                client_id,
                question,
                answers,
                settings,
                created_at,
                timestamp,
            } => ContentBlock::Poll {
                client_id,
                question,
                answers,
                settings,
                created_at,
                timestamp,
            },
            Tagged::Unknown => ContentBlock::Unknown(value),
        })
    }
}

/// Manual `Deserialize` for [`Attribution`]; see the note on the `ContentBlock`
/// impl for why `Unknown` needs this instead of a derived `#[serde(untagged)]`.
impl<'de> Deserialize<'de> for Attribution {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "lowercase")]
        enum Tagged {
            Post {
                url: String,
                post: Option<AttributionPost>,
                blog: Option<AttributionBlog>,
            },
            Link {
                url: String,
            },
            Blog {
                blog: Option<AttributionBlog>,
                url: Option<String>,
            },
            App {
                url: String,
                app_name: Option<String>,
                display_text: Option<String>,
                logo: Option<Box<MediaObject>>,
            },
            #[serde(other)]
            Unknown,
        }

        let value = serde_json::Value::deserialize(deserializer)?;
        let tagged: Tagged =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(match tagged {
            Tagged::Post { url, post, blog } => Attribution::Post { url, post, blog },
            Tagged::Link { url } => Attribution::Link { url },
            Tagged::Blog { blog, url } => Attribution::Blog { blog, url },
            Tagged::App {
                url,
                app_name,
                display_text,
                logo,
            } => Attribution::App {
                url,
                app_name,
                display_text,
                logo,
            },
            Tagged::Unknown => Attribution::Unknown(value),
        })
    }
}

/// Manual `Deserialize` for [`LayoutBlock`]; see the note on the `ContentBlock`
/// impl for why `Unknown` needs this instead of a derived `#[serde(untagged)]`.
impl<'de> Deserialize<'de> for LayoutBlock {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "lowercase")]
        enum Tagged {
            Rows {
                display: Vec<DisplayBlock>,
                truncate_after: Option<i64>,
            },
            Ask {
                blocks: Vec<usize>,
                attribution: Option<AskAttribution>,
            },
            Condensed {
                truncate_after: Option<i64>,
                blocks: Option<Vec<usize>>,
            },
            #[serde(other)]
            Unknown,
        }

        let value = serde_json::Value::deserialize(deserializer)?;
        let tagged: Tagged =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(match tagged {
            Tagged::Rows {
                display,
                truncate_after,
            } => LayoutBlock::Rows {
                display,
                truncate_after,
            },
            Tagged::Ask {
                blocks,
                attribution,
            } => LayoutBlock::Ask {
                blocks,
                attribution,
            },
            Tagged::Condensed {
                truncate_after,
                blocks,
            } => LayoutBlock::Condensed {
                truncate_after,
                blocks,
            },
            Tagged::Unknown => LayoutBlock::Unknown(value),
        })
    }
}

/// Deserializes an attribution field that may be a JSON object or an empty array.
///
/// The Tumblr API sometimes returns `"attribution": []` instead of omitting the field
/// or using `null`. Since `Attribution` is an internally-tagged enum expecting an object,
/// an empty array would cause a "missing field `type`" error. This deserializer treats
/// arrays as `None` and objects as `Some(Attribution)`.
fn deserialize_attribution<'de, D>(deserializer: D) -> Result<Option<Attribution>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Array(_)) => Ok(None),
        Some(obj @ serde_json::Value::Object(_)) => serde_json::from_value(obj)
            .map(Some)
            .map_err(serde::de::Error::custom),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected object, array, or null for attribution, got {}",
            crate::kind_of(&other),
        ))),
    }
}

/// Deserializes a video block's `media` field, which the NPF spec defines as a
/// single `MediaObject` but which the API sometimes returns as an array instead.
///
/// Accepts either shape; an array's first element is used and an empty array
/// deserializes to `None`.
fn deserialize_media_object_lenient<'de, D>(
    deserializer: D,
) -> Result<Option<Box<MediaObject>>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum MediaOneOrMany {
        One(Box<MediaObject>),
        Many(Vec<MediaObject>),
    }

    let value: Option<MediaOneOrMany> = Option::deserialize(deserializer)?;
    Ok(value.and_then(|v| match v {
        MediaOneOrMany::One(obj) => Some(obj),
        MediaOneOrMany::Many(vec) => vec.into_iter().next().map(Box::new),
    }))
}

/// Deserializes a metadata field's `id` value as a string.
///
/// Deserializes a string field that may be `false` instead of a string.
///
/// The Tumblr API sometimes returns `false` for string fields (like `embed_html`)
/// when an embed is unavailable. This deserializer coerces `false` → `None`.
fn deserialize_string_or_false<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) | Some(serde_json::Value::Bool(false)) => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected a string or false, got {}",
            crate::kind_of(&other)
        ))),
    }
}

/// This section of the NPF specification is largely undocumented, and the
/// Tumblr API is not clear on what sort of fields will be returned in a
/// `metadata` object. Usually, this looks like `{ "id": "some-id" }`, however
/// sometimes the Tumblr API will also return a nubmer instead of a string. This
/// function ensures it always gets written to a string.
fn deserialize_metadata_id<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expeted either a string or number, got {}",
            crate::kind_of(&other)
        ))),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_text_block_creation() {
        let block = ContentBlock::text("Hello, world!");
        match block {
            ContentBlock::Text { text, .. } => {
                assert_eq!(text, "Hello, world!");
            }
            _ => panic!("Expected text block"),
        }
    }

    #[test]
    fn test_heading_block_creation() {
        for (block, expected) in [
            (ContentBlock::heading("Title"), "heading1"),
            (ContentBlock::subheading("Title"), "heading2"),
        ] {
            match block {
                ContentBlock::Text { text, subtype, .. } => {
                    assert_eq!(text, "Title");
                    assert_eq!(subtype.as_deref(), Some(expected));
                }
                _ => panic!("Expected text block"),
            }
        }
    }

    #[test]
    fn test_link_block_creation() {
        let block = ContentBlock::link("https://example.com");
        match block {
            ContentBlock::Link { url, .. } => {
                assert_eq!(url, "https://example.com");
            }
            _ => panic!("Expected link block"),
        }
    }

    #[test]
    fn test_image_block_creation() {
        let block = ContentBlock::image("https://example.com/image.jpg");
        match block {
            ContentBlock::Image { media, .. } => {
                assert_eq!(media.len(), 1);
                assert_eq!(media[0].url, "https://example.com/image.jpg");
            }
            _ => panic!("Expected image block"),
        }
    }

    #[test]
    fn test_audio_block_creation() {
        let block = ContentBlock::audio("https://spotify.com/track/123", "spotify");
        match block {
            ContentBlock::Audio {
                url,
                media,
                provider,
                ..
            } => {
                assert_eq!(url, Some("https://spotify.com/track/123".to_string()));
                assert!(media.is_none());
                assert_eq!(provider, Some("spotify".to_string()));
            }
            _ => panic!("Expected audio block"),
        }
    }

    #[test]
    fn test_video_block_creation() {
        let block = ContentBlock::video("https://youtube.com/watch?v=abc", "youtube");
        assert_eq!(
            serde_json::to_value(&block).unwrap(),
            serde_json::json!({
                "type": "video",
                "url": "https://youtube.com/watch?v=abc",
                "provider": "youtube"
            })
        );
    }

    #[test]
    fn test_video_media_serializes_as_single_object() {
        let block = ContentBlock::Video {
            media: Some(Box::new(MediaObject {
                url: String::new(),
                media_type: Some("video/mp4".to_string()),
                media_key: None,
                identifier: Some("video-1".to_string()),
                width: None,
                height: None,
                original_dimensions_missing: None,
                cropped: None,
                has_original_dimensions: None,
                colors: None,
            })),
            url: None,
            provider: Some("tumblr".to_string()),
            embed_html: None,
            embed_iframe: None,
            embed_url: None,
            poster: None,
            attribution: None,
            can_autoplay_on_cellular: None,
            duration: None,
            metadata: None,
        };

        let value = serde_json::to_value(&block).unwrap();
        assert!(value["media"].is_object());
        assert_eq!(value["media"]["identifier"], "video-1");
    }

    #[test]
    fn test_video_media_deserializes_from_array() {
        let json = serde_json::json!({
            "type": "video",
            "media": [{"url": "https://example.com/video.mp4", "type": "video/mp4"}]
        });
        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Video { media, .. } => {
                let media = media.expect("expected media object");
                assert_eq!(media.url, "https://example.com/video.mp4");
            }
            _ => panic!("Expected video block"),
        }
    }

    #[test]
    fn test_attribution_serialization() {
        let attr = Attribution::Link {
            url: "https://source.com".to_string(),
        };
        let json = serde_json::to_string(&attr).unwrap();
        assert!(json.contains("\"type\":\"link\""));
        assert!(json.contains("\"url\":\"https://source.com\""));
    }

    #[test]
    fn test_paywall_subtype() {
        let subtype = PaywallSubtype::Cta;
        let json = serde_json::to_string(&subtype).unwrap();
        assert_eq!(json, "\"cta\"");
    }

    #[test]
    fn test_display_mode() {
        let mode = DisplayMode {
            mode_type: "weighted".to_string(),
        };
        let json = serde_json::to_string(&mode).unwrap();
        assert!(json.contains("\"type\":\"weighted\""));
    }

    #[test]
    fn test_poll_block_deserialization() {
        let json = serde_json::json!({
            "type": "poll",
            "client_id": "abc-123",
            "question": "Favorite color?",
            "answers": [
                { "client_id": "a1", "answer_text": "Red" },
                { "client_id": "a2", "answer_text": "Blue" }
            ],
            "settings": {
                "multiple_choice": true,
                "close_status": "open",
                "expire_after": 86400,
                "source": "tumblr"
            },
            "created_at": "2026-01-01 00:00:00 GMT",
            "timestamp": 1767225600
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Poll {
                client_id,
                question,
                answers,
                settings,
                created_at,
                timestamp,
            } => {
                assert_eq!(client_id, "abc-123");
                assert_eq!(question, "Favorite color?");
                assert_eq!(answers.len(), 2);
                assert_eq!(answers[0].answer_text, "Red");
                assert_eq!(answers[1].answer_text, "Blue");
                let settings = settings.unwrap();
                assert!(settings.multiple_choice);
                assert_eq!(settings.close_status.as_deref(), Some("open"));
                assert_eq!(settings.expire_after, Some(86400));
                assert_eq!(created_at.as_deref(), Some("2026-01-01 00:00:00 GMT"));
                assert_eq!(timestamp, Some(1767225600));
            }
            _ => panic!("Expected Poll block"),
        }
    }

    #[test]
    fn test_poll_block_minimal() {
        let json = serde_json::json!({
            "type": "poll",
            "client_id": "abc",
            "question": "Yes or no?",
            "answers": [
                { "client_id": "a1", "answer_text": "Yes" }
            ]
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Poll {
                settings,
                created_at,
                timestamp,
                ..
            } => {
                assert!(settings.is_none());
                assert!(created_at.is_none());
                assert!(timestamp.is_none());
            }
            _ => panic!("Expected Poll block"),
        }
    }

    #[test]
    fn test_unknown_content_block_type() {
        let json = serde_json::json!({
            "type": "hologram",
            "data": "something new"
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        assert!(matches!(block, ContentBlock::Unknown(_)));
    }

    #[test]
    fn test_unknown_attribution_type() {
        let json = serde_json::json!({
            "type": "ai_generated",
            "model": "test"
        });

        let attr: Attribution = serde_json::from_value(json).unwrap();
        assert!(matches!(attr, Attribution::Unknown(_)));
    }

    #[test]
    fn test_unknown_layout_type() {
        let json = serde_json::json!({
            "type": "carousel",
            "speed": 5
        });

        let layout: LayoutBlock = serde_json::from_value(json).unwrap();
        assert!(matches!(layout, LayoutBlock::Unknown(_)));
    }

    #[test]
    fn test_content_block_array_with_unknown_types() {
        let json = serde_json::json!([
            { "type": "text", "text": "hello" },
            { "type": "hologram", "data": "future" },
            { "type": "text", "text": "world" }
        ]);

        let blocks: Vec<ContentBlock> = serde_json::from_value(json).unwrap();
        assert_eq!(blocks.len(), 3);
        assert!(matches!(&blocks[0], ContentBlock::Text { text, .. } if text == "hello"));
        assert!(matches!(blocks[1], ContentBlock::Unknown(_)));
        assert!(matches!(&blocks[2], ContentBlock::Text { text, .. } if text == "world"));
    }

    #[test]
    fn test_unknown_content_block_round_trips_original_json() {
        let json = serde_json::json!({
            "type": "some_future_block",
            "payload": { "x": 1 }
        });

        let block: ContentBlock = serde_json::from_value(json.clone()).unwrap();
        match &block {
            ContentBlock::Unknown(value) => assert_eq!(value, &json),
            _ => panic!("Expected Unknown block"),
        }

        assert_eq!(serde_json::to_value(&block).unwrap(), json);
    }

    #[test]
    fn test_known_content_block_with_malformed_payload_still_errors() {
        let json = serde_json::json!({ "type": "text" });
        let result: Result<ContentBlock, _> = serde_json::from_value(json);
        assert!(result.is_err());
    }

    #[test]
    fn test_rows_layout_truncate_after_negative_one() {
        let json = serde_json::json!({
            "type": "rows",
            "display": [{ "blocks": [0] }],
            "truncate_after": -1
        });

        let layout: LayoutBlock = serde_json::from_value(json).unwrap();
        match layout {
            LayoutBlock::Rows { truncate_after, .. } => {
                assert_eq!(truncate_after, Some(-1));
            }
            _ => panic!("Expected Rows layout"),
        }
    }

    #[test]
    fn test_audio_metadata_empty_object() {
        let json = serde_json::json!({
            "type": "audio",
            "url": "https://spotify.com/track/123",
            "metadata": {}
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Audio { metadata, .. } => {
                let metadata = metadata.expect("expected metadata object");
                assert!(metadata.id.is_none());
            }
            _ => panic!("Expected Audio block"),
        }
    }

    #[test]
    fn test_video_metadata_numeric_id() {
        let json = serde_json::json!({
            "type": "video",
            "url": "https://vimeo.com/123456789",
            "metadata": { "id": 123456789 }
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Video { metadata, .. } => {
                let metadata = metadata.expect("expected metadata object");
                assert_eq!(metadata.id, Some("123456789".to_string()));
            }
            _ => panic!("Expected Video block"),
        }
    }

    #[test]
    fn test_paywall_unrecognized_subtype() {
        let json = serde_json::json!({
            "type": "paywall",
            "subtype": "some_future_subtype"
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Paywall { subtype, .. } => {
                assert!(matches!(subtype, Some(PaywallSubtype::Unknown(_))));
            }
            _ => panic!("Expected Paywall block"),
        }
    }

    #[test]
    fn test_text_indent_level_round_trips() {
        let json = serde_json::json!({
            "type": "text",
            "text": "Nested item",
            "subtype": "unordered-list-item",
            "indent_level": 3
        });

        let block: ContentBlock = serde_json::from_value(json.clone()).unwrap();
        match &block {
            ContentBlock::Text { indent_level, .. } => {
                assert_eq!(*indent_level, Some(3));
            }
            _ => panic!("Expected Text block"),
        }

        let value = serde_json::to_value(&block).unwrap();
        assert_eq!(value["indent_level"], 3);
    }

    #[test]
    fn test_condensed_layout_with_truncate_after() {
        let json = serde_json::json!({
            "type": "condensed",
            "truncate_after": 2
        });

        let layout: LayoutBlock = serde_json::from_value(json.clone()).unwrap();
        match layout {
            LayoutBlock::Condensed {
                truncate_after,
                blocks,
            } => {
                assert_eq!(truncate_after, Some(2));
                assert!(blocks.is_none());
            }
            _ => panic!("Expected Condensed layout"),
        }
    }

    #[test]
    fn test_condensed_layout_with_blocks_round_trips() {
        let json = serde_json::json!({
            "type": "condensed",
            "blocks": [0, 1, 2]
        });

        let layout: LayoutBlock = serde_json::from_value(json.clone()).unwrap();
        match &layout {
            LayoutBlock::Condensed {
                truncate_after,
                blocks,
            } => {
                assert!(truncate_after.is_none());
                assert_eq!(blocks, &Some(vec![0, 1, 2]));
            }
            _ => panic!("Expected Condensed layout"),
        }

        assert_eq!(serde_json::to_value(&layout).unwrap(), json);
    }

    #[test]
    fn test_paywall_title_and_color_round_trip() {
        let json = serde_json::json!({
            "type": "paywall",
            "subtype": "divider",
            "title": "Keep reading",
            "color": "#eeeeee"
        });

        let block: ContentBlock = serde_json::from_value(json.clone()).unwrap();
        match &block {
            ContentBlock::Paywall { title, color, .. } => {
                assert_eq!(title.as_deref(), Some("Keep reading"));
                assert_eq!(color.as_deref(), Some("#eeeeee"));
            }
            _ => panic!("Expected Paywall block"),
        }

        assert_eq!(serde_json::to_value(&block).unwrap(), json);
    }

    #[test]
    fn test_image_colors_feedback_token_and_poster() {
        let json = serde_json::json!({
            "type": "image",
            "media": [{ "url": "https://example.com/image.jpg", "type": "image/jpeg" }],
            "colors": { "c0": "abcdef", "c1": "123456" },
            "feedback_token": "gif-search-token",
            "poster": { "url": "https://example.com/poster.jpg" }
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Image {
                colors,
                feedback_token,
                poster,
                ..
            } => {
                let colors = colors.expect("expected colors map");
                assert_eq!(colors.get("c0").map(String::as_str), Some("abcdef"));
                assert_eq!(colors.get("c1").map(String::as_str), Some("123456"));
                assert_eq!(feedback_token.as_deref(), Some("gif-search-token"));
                let poster = poster.expect("expected poster media object");
                assert_eq!(poster.url, "https://example.com/poster.jpg");
            }
            _ => panic!("Expected Image block"),
        }
    }

    #[test]
    fn test_image_poster_deserializes_from_array() {
        let json = serde_json::json!({
            "type": "image",
            "media": [{ "url": "https://example.com/image.jpg" }],
            "poster": [{ "url": "https://example.com/poster.jpg" }]
        });

        let block: ContentBlock = serde_json::from_value(json).unwrap();
        match block {
            ContentBlock::Image { poster, .. } => {
                let poster = poster.expect("expected poster media object");
                assert_eq!(poster.url, "https://example.com/poster.jpg");
            }
            _ => panic!("Expected Image block"),
        }
    }

    #[test]
    fn test_attribution_blog_url_round_trips() {
        let json = serde_json::json!({
            "type": "blog",
            "blog": { "uuid": "t:abc123" },
            "url": "https://randerson.tumblr.com"
        });

        let attr: Attribution = serde_json::from_value(json.clone()).unwrap();
        match &attr {
            Attribution::Blog { url, .. } => {
                assert_eq!(url.as_deref(), Some("https://randerson.tumblr.com"));
            }
            _ => panic!("Expected Blog attribution"),
        }

        assert_eq!(serde_json::to_value(&attr).unwrap(), json);
    }

    #[test]
    fn test_link_author_and_site_name_round_trip() {
        let json = serde_json::json!({
            "type": "link",
            "url": "https://example.com/article",
            "author": "Jane Doe",
            "site_name": "Example News"
        });

        let block: ContentBlock = serde_json::from_value(json.clone()).unwrap();
        match &block {
            ContentBlock::Link {
                author, site_name, ..
            } => {
                assert_eq!(author.as_deref(), Some("Jane Doe"));
                assert_eq!(site_name.as_deref(), Some("Example News"));
            }
            _ => panic!("Expected Link block"),
        }

        assert_eq!(serde_json::to_value(&block).unwrap(), json);
    }

    #[test]
    fn test_audio_helper_requires_provider() {
        let block = ContentBlock::audio("https://tumblr.com/audio/123", "tumblr");
        match block {
            ContentBlock::Audio { provider, url, .. } => {
                assert_eq!(provider.as_deref(), Some("tumblr"));
                assert_eq!(url.as_deref(), Some("https://tumblr.com/audio/123"));
            }
            _ => panic!("Expected Audio block"),
        }
    }
}
