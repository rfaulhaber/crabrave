//! Neue Post Format (NPF) types
//!
//! NPF is Tumblr's modern content representation system that uses structured content blocks
//! instead of legacy post types. It provides a flexible way to create rich, mixed-media posts.
//!
//! See [this](https://www.tumblr.com/docs/npf) for Tumblr's NPF specification.

use crate::models::PostId;
use crate::text_enum::text_enum;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;

/// A content block in the NPF format
///
/// Content blocks are the building pieces of NPF posts. The methods here create
/// simple ones; for more options, build the block's own type and convert it:
///
/// ```
/// use crabrave::npf::{ContentBlock, TextBlock, TextSubtype};
///
/// let item: ContentBlock = TextBlock::new("Milk")
///     .subtype(TextSubtype::UnorderedListItem)
///     .into();
/// ```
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
    Text(TextBlock),
    /// Image content block
    Image(ImageBlock),
    /// Link content block
    Link(LinkBlock),
    /// Audio content block
    Audio(AudioBlock),
    /// Video content block
    Video(VideoBlock),
    /// Paywall content block for premium content
    Paywall(PaywallBlock),
    /// Poll content block
    Poll(PollBlock),
    /// Catch-all preserving the original JSON of unrecognized content block types.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the captured value unchanged on serialization.
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

/// Text content
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TextBlock {
    /// The text content
    pub text: String,
    /// Optional subtype, which gives the text a meaning and a look
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtype: Option<TextSubtype>,
    /// Optional inline formatting
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatting: Option<Vec<InlineFormat>>,
    /// Indentation level, from 0 to 7.
    ///
    /// Only meaningful for the `ordered-list-item`, `unordered-list-item`,
    /// and `indented` subtypes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent_level: Option<u8>,
}

text_enum! {
    /// Meaning of a text block, which clients use to style it
    pub enum TextSubtype {
        /// Post heading
        Heading1 = "heading1",
        /// Section subheading
        Heading2 = "heading2",
        /// Text in a large cursive font
        Quirky = "quirky",
        /// Short quotation
        Quote = "quote",
        /// Longer quotation or photo caption
        Indented = "indented",
        /// Line of a chat, in a monospace font
        Chat = "chat",
        /// Item of a numbered list
        OrderedListItem = "ordered-list-item",
        /// Item of a bulleted list
        UnorderedListItem = "unordered-list-item",
    }
}

/// An image
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ImageBlock {
    /// Media objects for this image
    pub media: Vec<MediaObject>,
    /// Optional alt text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
    /// Optional caption
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Optional attribution for the image source
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_attribution"
    )]
    pub attribution: Option<Attribution>,
    /// Dominant colors of the image, keyed `c0` to `c9`, as hex strings
    /// without a `#`
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "crate::empty_object_as_none"
    )]
    pub colors: Option<BTreeMap<String, String>>,
    /// Identifier for the GIF search result this image came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback_token: Option<String>,
    /// Still image to show in place of a GIF
    ///
    /// Tumblr's specification lists it here, but its example has it on each
    /// size instead; see [`MediaObject::poster`].
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_media_object_lenient"
    )]
    pub poster: Option<Box<MediaObject>>,
    /// EXIF metadata from the original image.
    ///
    /// Not in the NPF spec; the API sends it on the block, next to `media`.
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "crate::empty_object_as_none"
    )]
    pub exif: Option<Box<MediaExif>>,
}

/// A link, shown as a card
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LinkBlock {
    /// The URL to link to
    pub url: String,
    /// Optional display text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Optional description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Optional poster/thumbnail images
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_media_objects"
    )]
    pub poster: Option<Vec<MediaObject>>,
    /// Content author, auto-populated from OpenGraph data when the block
    /// is created with only a `url`.
    ///
    /// Populated values are capped at 140 characters in that path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Name of the site the link points to, auto-populated from
    /// OpenGraph data when the block is created with only a `url`.
    ///
    /// Populated values are capped at 140 characters in that path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_name: Option<String>,
}

/// Audio, either hosted by Tumblr or by an external provider
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AudioBlock {
    /// Media objects for this audio (used for Tumblr-hosted audio)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<Box<MediaObject>>,
    /// External audio URL (used for external providers like Spotify, Soundcloud)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Audio provider (tumblr, spotify, soundcloud, bandcamp, etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Optional artist name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// Optional album name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// Optional track title
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Optional embed HTML for external providers
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_string_or_false"
    )]
    pub embed_html: Option<String>,
    /// Optional embed URL for external providers
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embed_url: Option<String>,
    /// Optional poster/thumbnail images
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_media_objects"
    )]
    pub poster: Option<Vec<MediaObject>>,
    /// Optional attribution for the audio source
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_attribution"
    )]
    pub attribution: Option<Attribution>,
    /// Optional metadata from the provider
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<AudioMetadata>,
}

/// Video, either hosted by Tumblr or by an external provider
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct VideoBlock {
    /// Media object for this video (used for Tumblr-hosted video)
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_media_object_lenient"
    )]
    pub media: Option<Box<MediaObject>>,
    /// External video URL (used for external providers like YouTube, Vimeo)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Video provider (tumblr, youtube, vimeo, etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Optional embed HTML for external providers
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_string_or_false"
    )]
    pub embed_html: Option<String>,
    /// Optional embed iframe for external providers
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embed_iframe: Option<EmbedIframe>,
    /// Optional embed URL for external providers
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embed_url: Option<String>,
    /// Optional poster/thumbnail images
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_media_objects"
    )]
    pub poster: Option<Vec<MediaObject>>,
    /// Optional attribution for the video source
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_attribution"
    )]
    pub attribution: Option<Attribution>,
    /// Whether the video can autoplay on cellular connections
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_autoplay_on_cellular: Option<bool>,
    /// Video duration in milliseconds
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_whole_number"
    )]
    pub duration: Option<u64>,
    /// Optional metadata from the provider
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<VideoMetadata>,
}

/// A paywall for premium content
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PaywallBlock {
    /// Paywall subtype
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtype: Option<PaywallSubtype>,
    /// URL for the paywall CTA
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Text for the paywall CTA
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Whether the paywall is for supporters only
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_visible: Option<bool>,
    /// The CTA title that appears above the main text.
    ///
    /// Required by the spec for the `cta` and `disabled` subtypes; absent
    /// otherwise, hence `Option` here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Divider color as a hex string (e.g. `#eeeeee`).
    ///
    /// Only applicable to the `divider` subtype.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// A poll
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PollBlock {
    /// Unique client-side identifier for this poll
    pub client_id: String,
    /// The poll question
    pub question: String,
    /// Available answers
    pub answers: Vec<PollAnswer>,
    /// Poll settings (voting rules, expiration, etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<PollSettings>,
    /// When the poll was created (human-readable)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    /// When the poll was created (Unix timestamp)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<i64>,
}

/// Inline formatting for text blocks
///
/// Positions count Unicode code points, not bytes, so an offset from
/// [`str::find`] only works for ASCII text. Convert it with
/// `text[..offset].chars().count()`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InlineFormat {
    /// Start position in the text (inclusive)
    pub start: usize,
    /// End position in the text (exclusive)
    pub end: usize,
    /// Format type
    #[serde(rename = "type")]
    pub format_type: FormatType,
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

text_enum! {
    /// Kind of inline formatting
    pub enum FormatType {
        /// Bold text
        Bold = "bold",
        /// Italic text
        Italic = "italic",
        /// Struck-through text
        Strikethrough = "strikethrough",
        /// Small text
        Small = "small",
        /// Link to a URL, made with [`InlineFormat::link`]
        Link = "link",
        /// Mention of a blog, made with [`InlineFormat::mention`]
        Mention = "mention",
        /// Colored text, made with [`InlineFormat::color`]
        Color = "color",
    }
}

/// Reference to a blog (for mentions)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
    /// Dominant colors of the image, keyed `c0` to `c9`, as hex strings
    /// without a `#`
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "crate::empty_object_as_none"
    )]
    pub colors: Option<BTreeMap<String, String>>,
    /// Still image to show in place of a GIF of this size
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_media_object_lenient"
    )]
    pub poster: Option<Box<MediaObject>>,
}

/// EXIF metadata from an image
///
/// Only `Time` has been observed live, as a string. Numbers are accepted for
/// every field and kept as strings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
    Post(PostAttribution),
    /// Attribution to a link/website
    Link(LinkAttribution),
    /// Attribution to a blog
    Blog(BlogAttribution),
    /// Attribution to an app
    App(AppAttribution),
    /// Catch-all preserving the original JSON of unrecognized attribution types.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the captured value unchanged on serialization.
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

/// Attribution to another post
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PostAttribution {
    /// URL of the source post
    pub url: String,
    /// Post data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post: Option<AttributionPost>,
    /// Blog data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<AttributionBlog>,
}

/// Attribution to a link or website
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LinkAttribution {
    /// URL of the source
    pub url: String,
}

/// Attribution to a blog
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BlogAttribution {
    /// Blog data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<AttributionBlog>,
    /// URL of the blog.
    ///
    /// Present in the spec's worked example but absent from its own
    /// property table, so presence is not guaranteed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Attribution to an app
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AppAttribution {
    /// URL of the app
    pub url: String,
    /// App name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    /// App display text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_text: Option<String>,
    /// App logo (boxed to reduce enum size)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<Box<MediaObject>>,
}

/// Post data for attribution
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AttributionPost {
    /// Post ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<PostId>,
}

/// Blog data for attribution
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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

text_enum! {
    /// Paywall subtype for premium content blocks
    pub enum PaywallSubtype {
        /// Call-to-action paywall
        Cta = "cta",
        /// Divider paywall (content below is hidden)
        Divider = "divider",
        /// Disabled paywall
        Disabled = "disabled",
    }
}

/// A single answer option in a poll
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PollAnswer {
    /// Unique client-side identifier for this answer
    pub client_id: String,
    /// Display text for this answer
    pub answer_text: String,
}

/// Settings controlling poll behavior
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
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
    Rows(RowsLayout),
    /// Ask layout - for ask/answer posts
    Ask(AskLayout),
    /// Condensed layout - deprecated, replaced by
    /// [`RowsLayout::truncate_after`].
    ///
    /// Per the NPF spec, a post created with this layout has it ignored by
    /// the backend; it's modeled here only so existing posts that still carry
    /// one round-trip through fetch/modify/edit without loss. `truncate_after`
    /// and `blocks` are mutually exclusive in the spec's own docs (one implies
    /// the other is absent), but both are `Option` here to tolerate whatever
    /// shape the API actually returns.
    Condensed(CondensedLayout),
    /// Catch-all preserving the original JSON of unrecognized layout types.
    /// Prevents deserialization failures when the API introduces new types and
    /// round-trips the captured value unchanged on serialization.
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

/// Arranges blocks in rows
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(from = "RawRowsLayout")]
#[non_exhaustive]
pub struct RowsLayout {
    /// Display configuration
    pub display: Vec<DisplayBlock>,
    /// Index after which to truncate (for "read more" functionality).
    ///
    /// Per the NPF spec this may be `-1` when the read-more should come
    /// before all blocks, so it is signed rather than `usize`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncate_after: Option<i64>,
}

/// The forms in which Tumblr's specification shows a rows layout.
#[derive(Deserialize)]
struct RawRowsLayout {
    #[serde(default)]
    display: Vec<DisplayBlock>,
    /// Block indices of each row, used by an example in place of `display`
    #[serde(default)]
    rows: Vec<Vec<usize>>,
    truncate_after: Option<i64>,
}

impl From<RawRowsLayout> for RowsLayout {
    fn from(raw: RawRowsLayout) -> Self {
        let display = if raw.display.is_empty() {
            raw.rows.into_iter().map(DisplayBlock::new).collect()
        } else {
            raw.display
        };
        Self {
            display,
            truncate_after: raw.truncate_after,
        }
    }
}

/// Marks the blocks that form the question of an ask
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AskLayout {
    /// Content block indices that form the ask
    pub blocks: Vec<usize>,
    /// The blog that asked, or `None` if the ask is anonymous
    #[serde(
        skip_serializing_if = "Option::is_none",
        default,
        deserialize_with = "deserialize_attribution"
    )]
    pub attribution: Option<Attribution>,
}

/// Condensed layout, deprecated in favor of [`RowsLayout::truncate_after`]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CondensedLayout {
    /// Index after which to truncate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncate_after: Option<i64>,
    /// Content block indices covered by this layout, sequential from 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<usize>>,
}

/// Display block within a layout
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DisplayBlock {
    /// Indices of the content blocks to display in this row
    pub blocks: Vec<usize>,
    /// Display mode for the blocks in this row
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<DisplayMode>,
}

/// Display mode for blocks in a row
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DisplayMode {
    /// Mode type
    #[serde(rename = "type")]
    pub mode_type: DisplayModeType,
}

text_enum! {
    /// How the blocks in a row are laid out
    pub enum DisplayModeType {
        /// Blocks share the width of the row (the default)
        Weighted = "weighted",
        /// Blocks are full-width pages to swipe through
        ///
        /// Tumblr lets only some creators post these.
        Carousel = "carousel",
    }
}

impl ContentBlock {
    /// Creates a simple text content block
    pub fn text(text: impl Into<String>) -> Self {
        TextBlock::new(text).into()
    }

    /// Creates a post heading, a text block with the `heading1` subtype
    pub fn heading(text: impl Into<String>) -> Self {
        TextBlock::new(text).subtype(TextSubtype::Heading1).into()
    }

    /// Creates a section subheading, a text block with the `heading2` subtype
    pub fn subheading(text: impl Into<String>) -> Self {
        TextBlock::new(text).subtype(TextSubtype::Heading2).into()
    }

    /// Creates a link content block
    pub fn link(url: impl Into<String>) -> Self {
        LinkBlock::new(url).into()
    }

    /// Creates an image content block from a URL
    pub fn image(url: impl Into<String>) -> Self {
        ImageBlock::new(MediaObject::new(url)).into()
    }

    /// Creates an audio content block from a URL, for external providers.
    ///
    /// Per the NPF spec, `provider` must always be present alongside either
    /// `media` or `url`; the spec's property table marks `provider` optional,
    /// but that contradicts its own prose and is not a safe contract to
    /// build against. Use `"tumblr"` for native audio, or the name of a
    /// trusted third-party provider (Spotify, SoundCloud, Bandcamp, etc.).
    pub fn audio(url: impl Into<String>, provider: impl Into<String>) -> Self {
        AudioBlock::external(url, provider).into()
    }

    /// Creates a video content block from a URL, for external providers.
    ///
    /// `provider` names the trusted third party that hosts the video, such as
    /// `"youtube"` or `"vimeo"`. Tumblr assumes a block without one is native
    /// Tumblr video. To upload a video, use
    /// [`add_video`](crate::handlers::posts::CreatePostBuilder::add_video).
    pub fn video(url: impl Into<String>, provider: impl Into<String>) -> Self {
        VideoBlock::external(url, provider).into()
    }
}

impl TextBlock {
    /// Creates a text block
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Sets the subtype, such as a quote or a list item
    #[must_use]
    pub fn subtype(mut self, subtype: TextSubtype) -> Self {
        self.subtype = Some(subtype);
        self
    }

    /// Sets the inline formatting
    #[must_use]
    pub fn formatting(mut self, formatting: Vec<InlineFormat>) -> Self {
        self.formatting = Some(formatting);
        self
    }

    /// Sets the indentation level of a list item or indented text, from 0 to 7
    #[must_use]
    pub fn indent_level(mut self, indent_level: u8) -> Self {
        self.indent_level = Some(indent_level);
        self
    }
}

impl ImageBlock {
    /// Creates an image block
    pub fn new(media: MediaObject) -> Self {
        Self {
            media: vec![media],
            ..Self::default()
        }
    }

    /// Sets the alt text
    #[must_use]
    pub fn alt_text(mut self, alt_text: impl Into<String>) -> Self {
        self.alt_text = Some(alt_text.into());
        self
    }

    /// Sets the caption
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// Sets the attribution for the source
    #[must_use]
    pub fn attribution(mut self, attribution: impl Into<Attribution>) -> Self {
        self.attribution = Some(attribution.into());
        self
    }

    /// Sets the identifier of the GIF search result the image came from
    #[must_use]
    pub fn feedback_token(mut self, feedback_token: impl Into<String>) -> Self {
        self.feedback_token = Some(feedback_token.into());
        self
    }
}

impl LinkBlock {
    /// Creates a link block
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Sets the title
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the description
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the author of the linked content
    #[must_use]
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    /// Sets the name of the linked site
    #[must_use]
    pub fn site_name(mut self, site_name: impl Into<String>) -> Self {
        self.site_name = Some(site_name.into());
        self
    }

    /// Sets the poster or thumbnail images
    #[must_use]
    pub fn poster(mut self, poster: Vec<MediaObject>) -> Self {
        self.poster = Some(poster);
        self
    }
}

impl AudioBlock {
    /// Creates audio hosted by Tumblr, including an upload
    pub fn native(media: MediaObject) -> Self {
        Self {
            media: Some(Box::new(media)),
            provider: Some("tumblr".to_string()),
            ..Self::default()
        }
    }

    /// Creates audio hosted by an external provider, such as `"spotify"`
    pub fn external(url: impl Into<String>, provider: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            provider: Some(provider.into()),
            ..Self::default()
        }
    }

    /// Sets the track title
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the artist name
    #[must_use]
    pub fn artist(mut self, artist: impl Into<String>) -> Self {
        self.artist = Some(artist.into());
        self
    }

    /// Sets the album name
    #[must_use]
    pub fn album(mut self, album: impl Into<String>) -> Self {
        self.album = Some(album.into());
        self
    }

    /// Sets the poster or thumbnail images
    #[must_use]
    pub fn poster(mut self, poster: Vec<MediaObject>) -> Self {
        self.poster = Some(poster);
        self
    }

    /// Sets the attribution for the source
    #[must_use]
    pub fn attribution(mut self, attribution: impl Into<Attribution>) -> Self {
        self.attribution = Some(attribution.into());
        self
    }
}

impl VideoBlock {
    /// Creates a video hosted by Tumblr, including an upload
    pub fn native(media: MediaObject) -> Self {
        Self {
            media: Some(Box::new(media)),
            provider: Some("tumblr".to_string()),
            ..Self::default()
        }
    }

    /// Creates a video hosted by an external provider, such as `"youtube"`
    pub fn external(url: impl Into<String>, provider: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            provider: Some(provider.into()),
            ..Self::default()
        }
    }

    /// Sets the poster or thumbnail images
    #[must_use]
    pub fn poster(mut self, poster: Vec<MediaObject>) -> Self {
        self.poster = Some(poster);
        self
    }

    /// Sets the attribution for the source
    #[must_use]
    pub fn attribution(mut self, attribution: impl Into<Attribution>) -> Self {
        self.attribution = Some(attribution.into());
        self
    }
}

impl PaywallBlock {
    /// Creates a paywall block
    pub fn new(subtype: PaywallSubtype) -> Self {
        Self {
            subtype: Some(subtype),
            ..Self::default()
        }
    }
}

impl PollBlock {
    /// Creates a poll, given an identifier of your choosing, a question and its answers
    pub fn new(
        client_id: impl Into<String>,
        question: impl Into<String>,
        answers: Vec<PollAnswer>,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            question: question.into(),
            answers,
            ..Self::default()
        }
    }

    /// Sets the voting rules and expiration
    #[must_use]
    pub fn settings(mut self, settings: PollSettings) -> Self {
        self.settings = Some(settings);
        self
    }
}

impl PollAnswer {
    /// Creates an answer, given an identifier of your choosing and its text
    pub fn new(client_id: impl Into<String>, answer_text: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            answer_text: answer_text.into(),
        }
    }
}

impl InlineFormat {
    /// Creates formatting that needs only a type, such as bold or italic
    pub fn new(range: Range<usize>, format_type: FormatType) -> Self {
        Self {
            start: range.start,
            end: range.end,
            format_type,
            url: None,
            blog: None,
            hex: None,
        }
    }

    /// Links the text to a URL
    pub fn link(range: Range<usize>, url: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            ..Self::new(range, FormatType::Link)
        }
    }

    /// Turns the text into a mention of a blog
    pub fn mention(range: Range<usize>, blog: BlogReference) -> Self {
        Self {
            blog: Some(blog),
            ..Self::new(range, FormatType::Mention)
        }
    }

    /// Colors the text, given a hex color such as `"#ff492f"`
    pub fn color(range: Range<usize>, hex: impl Into<String>) -> Self {
        Self {
            hex: Some(hex.into()),
            ..Self::new(range, FormatType::Color)
        }
    }
}

impl BlogReference {
    /// Creates a reference to the blog with the given UUID
    pub fn new(uuid: impl Into<String>) -> Self {
        Self {
            uuid: uuid.into(),
            ..Self::default()
        }
    }
}

impl MediaObject {
    /// Creates a reference to existing media
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Creates a reference to media uploaded with the same request
    ///
    /// `identifier` is the one given to
    /// [`media_source`](crate::handlers::posts::CreatePostBuilder::media_source).
    pub fn upload(identifier: impl Into<String>) -> Self {
        Self {
            identifier: Some(identifier.into()),
            ..Self::default()
        }
    }

    /// Sets the MIME type
    #[must_use]
    pub fn media_type(mut self, media_type: impl Into<String>) -> Self {
        self.media_type = Some(media_type.into());
        self
    }

    /// Sets the width and height in pixels
    #[must_use]
    pub fn dimensions(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }
}

impl PostAttribution {
    /// Creates an attribution to the post at the given URL
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Sets the attributed post
    #[must_use]
    pub fn post(mut self, post: AttributionPost) -> Self {
        self.post = Some(post);
        self
    }

    /// Sets the attributed post's blog
    #[must_use]
    pub fn blog(mut self, blog: AttributionBlog) -> Self {
        self.blog = Some(blog);
        self
    }
}

impl LinkAttribution {
    /// Creates an attribution to the given URL
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }
}

impl BlogAttribution {
    /// Creates an attribution to a blog
    pub fn new(blog: AttributionBlog) -> Self {
        Self {
            blog: Some(blog),
            ..Self::default()
        }
    }
}

impl AppAttribution {
    /// Creates an attribution to the app at the given URL
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }
}

impl AttributionPost {
    /// Creates a reference to the post with the given ID
    pub fn new(id: impl Into<PostId>) -> Self {
        Self {
            id: Some(id.into()),
        }
    }
}

impl RowsLayout {
    /// Creates a layout from its rows
    pub fn new(display: Vec<DisplayBlock>) -> Self {
        Self {
            display,
            ..Self::default()
        }
    }

    /// Puts a "read more" after the block with this index, or before all blocks if it is -1
    #[must_use]
    pub fn truncate_after(mut self, truncate_after: i64) -> Self {
        self.truncate_after = Some(truncate_after);
        self
    }
}

impl DisplayBlock {
    /// Creates a row from the indices of its blocks
    pub fn new(blocks: Vec<usize>) -> Self {
        Self {
            blocks,
            ..Self::default()
        }
    }

    /// Sets how the row is displayed
    #[must_use]
    pub fn mode(mut self, mode: DisplayMode) -> Self {
        self.mode = Some(mode);
        self
    }
}

impl DisplayMode {
    /// Creates a display mode
    pub fn new(mode_type: DisplayModeType) -> Self {
        Self { mode_type }
    }
}

impl AskLayout {
    /// Creates a layout from the indices of the blocks that form the question
    pub fn new(blocks: Vec<usize>) -> Self {
        Self {
            blocks,
            ..Self::default()
        }
    }

    /// Sets the blog that asked
    #[must_use]
    pub fn attribution(mut self, attribution: impl Into<Attribution>) -> Self {
        self.attribution = Some(attribution.into());
        self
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
            Text(TextBlock),
            Image(ImageBlock),
            Link(LinkBlock),
            Audio(AudioBlock),
            Video(VideoBlock),
            Paywall(PaywallBlock),
            Poll(PollBlock),
            #[serde(other)]
            Unknown,
        }

        let value = serde_json::Value::deserialize(deserializer)?;
        let tagged: Tagged =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(match tagged {
            Tagged::Text(inner) => Self::Text(inner),
            Tagged::Image(inner) => Self::Image(inner),
            Tagged::Link(inner) => Self::Link(inner),
            Tagged::Audio(inner) => Self::Audio(inner),
            Tagged::Video(inner) => Self::Video(inner),
            Tagged::Paywall(inner) => Self::Paywall(inner),
            Tagged::Poll(inner) => Self::Poll(inner),
            Tagged::Unknown => Self::Unknown(value),
        })
    }
}

impl From<TextBlock> for ContentBlock {
    fn from(value: TextBlock) -> Self {
        Self::Text(value)
    }
}

impl From<ImageBlock> for ContentBlock {
    fn from(value: ImageBlock) -> Self {
        Self::Image(value)
    }
}

impl From<LinkBlock> for ContentBlock {
    fn from(value: LinkBlock) -> Self {
        Self::Link(value)
    }
}

impl From<AudioBlock> for ContentBlock {
    fn from(value: AudioBlock) -> Self {
        Self::Audio(value)
    }
}

impl From<VideoBlock> for ContentBlock {
    fn from(value: VideoBlock) -> Self {
        Self::Video(value)
    }
}

impl From<PaywallBlock> for ContentBlock {
    fn from(value: PaywallBlock) -> Self {
        Self::Paywall(value)
    }
}

impl From<PollBlock> for ContentBlock {
    fn from(value: PollBlock) -> Self {
        Self::Poll(value)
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
            Post(PostAttribution),
            Link(LinkAttribution),
            Blog(BlogAttribution),
            App(AppAttribution),
            #[serde(other)]
            Unknown,
        }

        let value = serde_json::Value::deserialize(deserializer)?;
        let tagged: Tagged =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(match tagged {
            Tagged::Post(inner) => Self::Post(inner),
            Tagged::Link(inner) => Self::Link(inner),
            Tagged::Blog(inner) => Self::Blog(inner),
            Tagged::App(inner) => Self::App(inner),
            Tagged::Unknown => Self::Unknown(value),
        })
    }
}

impl From<PostAttribution> for Attribution {
    fn from(value: PostAttribution) -> Self {
        Self::Post(value)
    }
}

impl From<LinkAttribution> for Attribution {
    fn from(value: LinkAttribution) -> Self {
        Self::Link(value)
    }
}

impl From<BlogAttribution> for Attribution {
    fn from(value: BlogAttribution) -> Self {
        Self::Blog(value)
    }
}

impl From<AppAttribution> for Attribution {
    fn from(value: AppAttribution) -> Self {
        Self::App(value)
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
            Rows(RowsLayout),
            Ask(AskLayout),
            Condensed(CondensedLayout),
            #[serde(other)]
            Unknown,
        }

        let value = serde_json::Value::deserialize(deserializer)?;
        let tagged: Tagged =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(match tagged {
            Tagged::Rows(inner) => Self::Rows(inner),
            Tagged::Ask(inner) => Self::Ask(inner),
            Tagged::Condensed(inner) => Self::Condensed(inner),
            Tagged::Unknown => Self::Unknown(value),
        })
    }
}

impl From<RowsLayout> for LayoutBlock {
    fn from(value: RowsLayout) -> Self {
        Self::Rows(value)
    }
}

impl From<AskLayout> for LayoutBlock {
    fn from(value: AskLayout) -> Self {
        Self::Ask(value)
    }
}

impl From<CondensedLayout> for LayoutBlock {
    fn from(value: CondensedLayout) -> Self {
        Self::Condensed(value)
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

/// Deserializes media objects that Tumblr sends as a list or as a single object.
fn deserialize_media_objects<'de, D>(deserializer: D) -> Result<Option<Vec<MediaObject>>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    let media = match value {
        None => return Ok(None),
        Some(list @ serde_json::Value::Array(_)) => serde_json::from_value(list),
        Some(object) => serde_json::from_value(object).map(|media| vec![media]),
    };
    media.map(Some).map_err(serde::de::Error::custom)
}

/// Deserializes a single media object that Tumblr sometimes sends in a list.
///
/// Only the first object of a list is kept.
fn deserialize_media_object_lenient<'de, D>(
    deserializer: D,
) -> Result<Option<Box<MediaObject>>, D::Error>
where
    D: Deserializer<'de>,
{
    let media = deserialize_media_objects(deserializer)?;
    Ok(media.and_then(|media| media.into_iter().next().map(Box::new)))
}

/// Deserializes a whole number, dropping any fraction.
///
/// The specification calls these fields integers, but Tumblr sends fractions
/// in other fields that it documents that way.
fn deserialize_whole_number<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(number) = Option::<serde_json::Number>::deserialize(deserializer)? else {
        return Ok(None);
    };
    number
        .as_u64()
        .or_else(|| {
            let float = number.as_f64().filter(|float| *float >= 0.0)?;
            Some(float as u64)
        })
        .map(Some)
        .ok_or_else(|| {
            serde::de::Error::custom(format!("expected a non-negative number, got {number}"))
        })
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
            ContentBlock::Text(TextBlock { text, .. }) => {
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
                ContentBlock::Text(TextBlock { text, subtype, .. }) => {
                    assert_eq!(text, "Title");
                    assert_eq!(subtype.as_ref().map(TextSubtype::as_str), Some(expected));
                }
                _ => panic!("Expected text block"),
            }
        }
    }

    #[test]
    fn test_link_block_creation() {
        let block = ContentBlock::link("https://example.com");
        match block {
            ContentBlock::Link(LinkBlock { url, .. }) => {
                assert_eq!(url, "https://example.com");
            }
            _ => panic!("Expected link block"),
        }
    }

    #[test]
    fn test_image_block_creation() {
        let block = ContentBlock::image("https://example.com/image.jpg");
        match block {
            ContentBlock::Image(ImageBlock { media, .. }) => {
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
            ContentBlock::Audio(AudioBlock {
                url,
                media,
                provider,
                ..
            }) => {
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
        let block = ContentBlock::from(VideoBlock::native(
            MediaObject::upload("video-1").media_type("video/mp4"),
        ));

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
            ContentBlock::Video(VideoBlock { media, .. }) => {
                let media = media.expect("expected media object");
                assert_eq!(media.url, "https://example.com/video.mp4");
            }
            _ => panic!("Expected video block"),
        }
    }

    #[test]
    fn test_attribution_serialization() {
        let attr = Attribution::Link(LinkAttribution {
            url: "https://source.com".to_string(),
        });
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
            mode_type: DisplayModeType::Weighted,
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
            ContentBlock::Poll(PollBlock {
                client_id,
                question,
                answers,
                settings,
                created_at,
                timestamp,
            }) => {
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
            ContentBlock::Poll(PollBlock {
                settings,
                created_at,
                timestamp,
                ..
            }) => {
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
        assert!(
            matches!(&blocks[0], ContentBlock::Text(TextBlock { text, .. }) if text == "hello")
        );
        assert!(matches!(blocks[1], ContentBlock::Unknown(_)));
        assert!(
            matches!(&blocks[2], ContentBlock::Text(TextBlock { text, .. }) if text == "world")
        );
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
            LayoutBlock::Rows(RowsLayout { truncate_after, .. }) => {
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
            ContentBlock::Audio(AudioBlock { metadata, .. }) => {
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
            ContentBlock::Video(VideoBlock { metadata, .. }) => {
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
            ContentBlock::Paywall(PaywallBlock { subtype, .. }) => {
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
            ContentBlock::Text(TextBlock { indent_level, .. }) => {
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
            LayoutBlock::Condensed(CondensedLayout {
                truncate_after,
                blocks,
            }) => {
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
            LayoutBlock::Condensed(CondensedLayout {
                truncate_after,
                blocks,
            }) => {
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
            ContentBlock::Paywall(PaywallBlock { title, color, .. }) => {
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
            ContentBlock::Image(ImageBlock {
                colors,
                feedback_token,
                poster,
                ..
            }) => {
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
            ContentBlock::Image(ImageBlock { poster, .. }) => {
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
            Attribution::Blog(BlogAttribution { url, .. }) => {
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
            ContentBlock::Link(LinkBlock {
                author, site_name, ..
            }) => {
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
            ContentBlock::Audio(AudioBlock { provider, url, .. }) => {
                assert_eq!(provider.as_deref(), Some("tumblr"));
                assert_eq!(url.as_deref(), Some("https://tumblr.com/audio/123"));
            }
            _ => panic!("Expected Audio block"),
        }
    }
}
