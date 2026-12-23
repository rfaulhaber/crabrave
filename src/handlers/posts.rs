//! Post creation, editing, and deletion API endpoints
//!
//! This module provides builders and types for working with Tumblr posts using
//! the Neue Post Format (NPF). Post operations are accessed through the Blogs handler:
//!
//! - `crab.blogs("blog").post("id").get()` - Fetch a post
//! - `crab.blogs("blog").post("id").delete()` - Delete a post
//! - `crab.blogs("blog").edit_from(&post)` - Edit a post
//! - `crab.blogs("blog").post("id").replace()` - Replace a post
//! - `crab.blogs("blog").create_post()` - Create a new post
//! - `crab.blogs("blog").reblog(parent_uuid, id, key)` - Reblog a post
//!
//! # Example
//!
//! ```no_run
//! # use crabrave::Crabrave;
//! # use crabrave::npf::ContentBlock;
//! # use crabrave::media::MediaSource;
//! # async fn example() -> Result<(), crabrave::CrabError> {
//! # let crab = Crabrave::builder()
//! #     .consumer_key("key")
//! #     .consumer_secret("secret")
//! #     .access_token("token")
//! #     .build()?;
//! // Create a post
//! let post = crab.blogs("my-blog")
//!     .create_post()
//!     .add_block(ContentBlock::text("Hello!"))
//!     .send()
//!     .await?;
//!
//! // Fetch a post
//! let post = crab.blogs("my-blog").post("123456").get().await?;
//!
//! // Delete a post
//! crab.blogs("my-blog").post("123456").delete().await?;
//! # Ok(())
//! # }
//! ```

use super::comma_list;
use crate::handlers::blog::{Post, PostState, PostType};
use crate::models::PostId;
use crate::path::api_path;
use crate::{
    BlogIdentifier, CrabError, CrabResult, Crabrave,
    media::{MediaSource, MediaUploads},
    npf::{AudioBlock, ContentBlock, ImageBlock, LayoutBlock, MediaObject, VideoBlock},
};
use serde::{Deserialize, Serialize};

/// Response from deleting a post
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeleteResponse {
    /// Post ID that was deleted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<PostId>,
}

/// Response from creating a post
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CreatePostResponse {
    /// ID of the created post
    pub id: PostId,
}

/// Response from muting a post's notifications
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MuteResponse {
    /// Whether the post is now muted
    #[serde(default)]
    pub muted: bool,
    /// Unix timestamp when the mute expires (0 means forever muted)
    #[serde(default)]
    pub mute_end_timestamp: i64,
}

/// Describes an upload to the block that shows it.
fn upload_object(identifier: &str, source: &MediaSource) -> MediaObject {
    let mut media = MediaObject::upload(identifier);
    media.media_type = source.mime_type().map(str::to_owned);
    media
}

/// The post that a reblog adds to
#[derive(Debug, Serialize)]
struct ReblogParent {
    parent_tumblelog_uuid: String,
    parent_post_id: PostId,
    reblog_key: String,
}

/// Body shared by the requests that create, edit and reblog posts
#[derive(Debug, Default, Serialize)]
struct PostBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<Vec<ContentBlock>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layout: Option<Vec<LayoutBlock>>,
    /// Added by [`into_request`](Self::into_request), which can reject them.
    #[serde(skip)]
    tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<PostState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    publish_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interactability_reblog: Option<String>,
    #[serde(flatten)]
    reblog: Option<ReblogParent>,
    /// Whether `layout` was copied from a post, and so refers to its content.
    #[serde(skip)]
    layout_is_copied: bool,
    #[serde(skip)]
    uploads: MediaUploads,
}

impl PostBody {
    /// Copies everything that an edit would otherwise reset.
    ///
    /// # Errors
    ///
    /// Returns what is missing if `post` doesn't have all of it.
    fn copy_of(post: &Post) -> Result<Self, &'static str> {
        if post.post_type != PostType::Blocks {
            return Err("it is in the legacy format, which has no content blocks");
        }
        if post.state.is_none() {
            return Err("it has no state");
        }
        if post.queued_state.as_deref() == Some("scheduled") && post.publish_on.is_none() {
            return Err("it is scheduled but has no publish_on");
        }
        let reblog = match (&post.parent_tumblelog_uuid, &post.parent_post_id) {
            (Some(uuid), Some(id)) => Some(ReblogParent {
                parent_tumblelog_uuid: uuid.clone(),
                parent_post_id: id.clone(),
                reblog_key: post.reblog_key.clone(),
            }),
            (None, None) if post.trail.is_empty() => None,
            _ => return Err("it is a reblog but doesn't name its parent"),
        };
        let not_empty = |text: &String| !text.is_empty();

        Ok(Self {
            content: Some(post.content.clone()),
            layout: Some(post.layout.clone()),
            tags: Some(post.tags.clone()),
            state: post.state.clone(),
            slug: post.slug.clone().filter(not_empty),
            publish_on: post.publish_on.clone(),
            source_url: post.source_url.clone().filter(not_empty),
            interactability_reblog: Some(post.interactability_reblog.clone()).filter(not_empty),
            reblog,
            layout_is_copied: true,
            ..Self::default()
        })
    }

    fn push(&mut self, block: ContentBlock) {
        self.content.get_or_insert_with(Vec::new).push(block);
    }

    /// Attaches a source, and adds the block that `block` makes for it.
    fn upload(&mut self, source: MediaSource, block: impl FnOnce(MediaObject) -> ContentBlock) {
        let identifier = self.uploads.generate_identifier();
        self.push(block(upload_object(&identifier, &source)));
        self.uploads.insert(identifier, source);
    }

    /// Returns the JSON to send and the files to upload with it.
    fn into_request(self) -> CrabResult<(serde_json::Value, Vec<(String, MediaSource)>)> {
        let mut json = serde_json::to_value(&self).map_err(|e| {
            CrabError::InvalidRequest(format!("failed to serialize request body: {e}"))
        })?;
        if let Some(tags) = &self.tags {
            json["tags"] = comma_list("tag", tags)?.into();
        }
        let uploads = self.uploads.into_parts(&json["content"])?;
        Ok((json, uploads))
    }

    /// Sends the body as a new post, which may be a reblog.
    async fn create(
        mut self,
        client: &Crabrave,
        blog: &BlogIdentifier,
    ) -> CrabResult<CreatePostResponse> {
        // An empty list clears the tags of an existing post. A new one has none.
        self.tags = self.tags.filter(|tags| !tags.is_empty());

        let path = api_path(&["blog", blog.as_str(), "posts"])?;
        let (json, uploads) = self.into_request()?;
        if uploads.is_empty() {
            client.post_json(&path, &json).await
        } else {
            client.post_multipart(&path, &json, uploads).await
        }
    }
}

/// Defines the setters that all the post builders have.
///
/// Attributes given after the builder's name are added to `publish_on`.
macro_rules! post_setters {
    ($builder:ident $(, $(#[$publish_on_meta:meta])+)?) => {
        impl $builder {
            /// Sets the content blocks, replacing any that were already added
            pub fn content(mut self, content: impl IntoIterator<Item = ContentBlock>) -> Self {
                self.body.content = Some(content.into_iter().collect());
                if self.body.layout_is_copied {
                    self.body.layout = None;
                }
                self
            }

            /// Adds a single content block
            pub fn add_block(mut self, block: impl Into<ContentBlock>) -> Self {
                self.body.push(block.into());
                self
            }

            /// Sets the layout for the content blocks
            pub fn layout(mut self, layout: impl IntoIterator<Item = LayoutBlock>) -> Self {
                self.body.layout = Some(layout.into_iter().collect());
                self.body.layout_is_copied = false;
                self
            }

            /// Sets the tags, which can't contain commas
            pub fn tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
                self.body.tags = Some(tags.into_iter().map(Into::into).collect());
                self
            }

            /// Sets the post state
            pub fn state(mut self, state: PostState) -> Self {
                self.body.state = Some(state);
                self
            }

            /// Sets a custom URL slug for the post
            pub fn slug(mut self, slug: impl Into<String>) -> Self {
                self.body.slug = Some(slug.into());
                self
            }

            /// Sets the exact future date and time (ISO 8601) to publish the post
            ///
            /// Ignored unless the state is [`PostState::Queue`].
            $($(#[$publish_on_meta])+)?
            pub fn publish_on(mut self, publish_on: impl Into<String>) -> Self {
                self.body.publish_on = Some(publish_on.into());
                self
            }

            /// Backdates the post to an exact date and time in the past (ISO 8601)
            ///
            /// This backdating does not affect when the post shows up in the Dashboard.
            pub fn date(mut self, date: impl Into<String>) -> Self {
                self.body.date = Some(date.into());
                self
            }

            /// Adds an image to upload, and a block that shows it
            pub fn add_image(mut self, source: MediaSource) -> Self {
                self.body.upload(source, |media| ImageBlock::new(media).into());
                self
            }

            /// Adds an audio file to upload, and a block that plays it
            pub fn add_audio(mut self, source: MediaSource) -> Self {
                self.body.upload(source, |media| AudioBlock::native(media).into());
                self
            }

            /// Adds a file to upload, for a block that you add yourself
            ///
            /// This is for blocks with more than a file, such as an image with
            /// alt text. `identifier` must match the block's
            /// [`MediaObject::upload`], and each upload needs its own. `json`
            /// is reserved, and so are spaces, non-ASCII characters and any of
            /// ``"#<>`?{}/%``.
            ///
            /// # Example
            ///
            /// ```no_run
            /// # use crabrave::Crabrave;
            /// # async fn example(crab: Crabrave) -> Result<(), crabrave::CrabError> {
            /// use crabrave::media::MediaSource;
            /// use crabrave::npf::{ImageBlock, MediaObject};
            ///
            /// crab.blogs("my-blog")
            ///     .create_post()
            ///     .add_block(ImageBlock::new(MediaObject::upload("cat")).alt_text("A cat"))
            ///     .media_source("cat", MediaSource::from_path("/path/to/cat.jpg")?)
            ///     .send()
            ///     .await?;
            /// # Ok(())
            /// # }
            /// ```
            pub fn media_source(
                mut self,
                identifier: impl Into<String>,
                source: MediaSource,
            ) -> Self {
                self.body.uploads.insert(identifier.into(), source);
                self
            }
        }
    };
}

post_setters!(CreatePostBuilder);
post_setters!(
    EditPostBuilder,
    ///
    /// Leaving it out of a [`replace`](crate::handlers::blog::BlogPost::replace)
    /// drops the schedule.
);
post_setters!(ReblogBuilder);

/// Builder for creating an NPF (Neue Post Format) post
///
/// NPF allows creating rich, structured posts with content blocks.
///
/// # Media Uploads
///
/// [`add_image`](Self::add_image), [`add_video`](Self::add_video) and
/// [`add_audio`](Self::add_audio) upload a file and add a block for it.
///
/// # Example
///
/// ```no_run
/// # use crabrave::Crabrave;
/// # use crabrave::npf::ContentBlock;
/// # use crabrave::media::MediaSource;
/// # async fn example() -> Result<(), crabrave::CrabError> {
/// # let crab = Crabrave::builder()
/// #     .consumer_key("key")
/// #     .consumer_secret("secret")
/// #     .access_token("token")
/// #     .build()?;
/// // Create a post with an uploaded image
/// let post = crab.blogs("my-blog")
///     .create_post()
///     .add_image(MediaSource::from_path("/path/to/image.jpg")?)
///     .tags(["photography"])
///     .send()
///     .await?;
/// # Ok(())
/// # }
/// ```
pub struct CreatePostBuilder {
    client: Crabrave,
    blog: BlogIdentifier,
    body: PostBody,
}

impl CreatePostBuilder {
    pub(crate) fn new(client: Crabrave, blog: BlogIdentifier) -> Self {
        Self {
            client,
            blog,
            body: PostBody {
                content: Some(Vec::new()),
                ..PostBody::default()
            },
        }
    }

    /// Adds a video to upload, and a block that plays it
    pub fn add_video(mut self, source: MediaSource) -> Self {
        self.body
            .upload(source, |media| VideoBlock::native(media).into());
        self
    }

    /// Sends the request to create the NPF post
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid
    /// - Content blocks are empty
    /// - A tag contains a comma
    /// - An upload's identifier is invalid, duplicated, or not used by a block
    /// - Network request fails
    /// - API returns an error
    pub async fn send(self) -> CrabResult<CreatePostResponse> {
        self.body.create(&self.client, &self.blog).await
    }
}

/// Builder for editing an existing post
///
/// Made by [`Blogs::edit_from`](crate::Blogs::edit_from), which starts with
/// the post as it is, or by
/// [`replace`](crate::handlers::blog::BlogPost::replace), which starts empty.
pub struct EditPostBuilder {
    client: Crabrave,
    blog: BlogIdentifier,
    id: PostId,
    /// Why the post that this was made from can't be edited.
    missing: Option<&'static str>,
    body: PostBody,
}

impl EditPostBuilder {
    pub(crate) fn new(client: Crabrave, blog: BlogIdentifier, id: PostId) -> Self {
        Self {
            client,
            blog,
            id,
            missing: None,
            body: PostBody::default(),
        }
    }

    pub(crate) fn from_post(client: Crabrave, blog: BlogIdentifier, post: &Post) -> Self {
        let mut builder = Self::new(client, blog, post.id.clone());
        match PostBody::copy_of(post) {
            Ok(body) => builder.body = body,
            Err(missing) => builder.missing = Some(missing),
        }
        builder
    }

    /// Adds a video to upload, and a block that plays it
    pub fn add_video(mut self, source: MediaSource) -> Self {
        self.body
            .upload(source, |media| VideoBlock::native(media).into());
        self
    }

    /// Sends the request to edit the post
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The post given to [`Blogs::edit_from`](crate::Blogs::edit_from) isn't complete
    /// - Authentication is invalid
    /// - The post doesn't exist
    /// - A tag contains a comma
    /// - An upload's identifier is invalid, duplicated, or not used by a block
    /// - Network request fails
    /// - API returns an error
    pub async fn send(self) -> CrabResult<EditPostResponse> {
        if let Some(missing) = self.missing {
            return Err(CrabError::InvalidParameter(format!(
                "post {} can't be edited as given, because {missing}; get it with post(id).get()",
                self.id
            )));
        }

        let path = api_path(&["blog", self.blog.as_str(), "posts", self.id.as_str()])?;
        let (json, uploads) = self.body.into_request()?;
        if uploads.is_empty() {
            self.client.put_json(&path, &json).await
        } else {
            self.client.put_multipart(&path, &json, uploads).await
        }
    }
}

/// Response from editing a post
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EditPostResponse {
    /// ID of the edited post, when the API returns it
    ///
    /// Tumblr gives a draft a new ID when an edit publishes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<PostId>,
}

/// Builder for reblogging a post
///
/// Allows adding content and tags when reblogging. Supports both simple
/// text comments and full NPF content blocks. Tumblr doesn't allow uploading
/// videos in reblogs.
///
/// # Example
///
/// ```no_run
/// # use crabrave::Crabrave;
/// # use crabrave::npf::ContentBlock;
/// # async fn example() -> Result<(), crabrave::CrabError> {
/// # let crab = Crabrave::builder()
/// #     .consumer_key("key")
/// #     .consumer_secret("secret")
/// #     .access_token("token")
/// #     .build()?;
/// // Simple text comment, sent as a single NPF text block
/// crab.blogs("my-blog")
///     .reblog("parent-blog-uuid", "123456", "reblogkey")
///     .comment("Great post!")
///     .tags(["reblog"])
///     .send()
///     .await?;
///
/// // NPF content blocks for richer comments
/// crab.blogs("my-blog")
///     .reblog("parent-blog-uuid", "123456", "reblogkey")
///     .content(vec![
///         ContentBlock::heading("My thoughts"),
///         ContentBlock::text("This is a really interesting post!"),
///     ])
///     .send()
///     .await?;
/// # Ok(())
/// # }
/// ```
pub struct ReblogBuilder {
    client: Crabrave,
    blog: BlogIdentifier,
    body: PostBody,
}

impl ReblogBuilder {
    pub(crate) fn new(
        client: Crabrave,
        blog: BlogIdentifier,
        parent_tumblelog_uuid: String,
        id: PostId,
        reblog_key: String,
    ) -> Self {
        Self {
            client,
            blog,
            body: PostBody {
                reblog: Some(ReblogParent {
                    parent_tumblelog_uuid,
                    parent_post_id: id,
                    reblog_key,
                }),
                ..PostBody::default()
            },
        }
    }

    /// Adds a simple text comment to the reblog
    ///
    /// Appended as an NPF text block, so it can be combined with
    /// [`add_block`](Self::add_block) in the order the calls are made. For
    /// richer content, use `content()` with NPF blocks instead.
    pub fn comment(self, comment: impl Into<String>) -> Self {
        self.add_block(ContentBlock::text(comment))
    }

    /// Sends the request to reblog the post
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid
    /// - The original post doesn't exist
    /// - Invalid reblog key
    /// - A tag contains a comma
    /// - An upload's identifier is invalid, duplicated, or not used by a block
    /// - Network request fails
    /// - API returns an error
    pub async fn send(self) -> CrabResult<CreatePostResponse> {
        self.body.create(&self.client, &self.blog).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_edit_post_builder() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");
        let builder = EditPostBuilder::new(client, blog, "123456".into())
            .add_block(crate::npf::ContentBlock::text("Updated content"))
            .tags(["updated", "edited"])
            .state(PostState::Published);

        assert_eq!(builder.id, "123456");
        assert!(builder.body.content.is_some());
        assert_eq!(builder.body.content.as_ref().unwrap().len(), 1);
        assert_eq!(
            builder.body.tags,
            Some(vec!["updated".to_string(), "edited".to_string()])
        );
        assert_eq!(builder.body.state, Some(PostState::Published));
    }

    #[test]
    fn test_reblog_builder_with_comment() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");
        let builder = ReblogBuilder::new(
            client,
            blog,
            "parent-uuid".to_string(),
            "123456".into(),
            "reblogkey".to_string(),
        )
        .comment("Great post!")
        .tags(["reblog", "interesting"])
        .state(PostState::Published);

        let parent = builder.body.reblog.as_ref().unwrap();
        assert_eq!(parent.parent_tumblelog_uuid, "parent-uuid");
        assert_eq!(parent.parent_post_id, "123456");
        assert_eq!(parent.reblog_key, "reblogkey");
        assert!(matches!(
            builder.body.content.as_deref(),
            Some([ContentBlock::Text(block)]) if block.text == "Great post!"
        ));
        assert_eq!(builder.body.tags.unwrap(), ["reblog", "interesting"]);
        assert_eq!(builder.body.state, Some(PostState::Published));
    }

    #[test]
    fn test_reblog_builder_with_npf_content() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");
        let builder = ReblogBuilder::new(
            client,
            blog,
            "parent-uuid".to_string(),
            "123456".into(),
            "reblogkey".to_string(),
        )
        .add_block(crate::npf::ContentBlock::text("My thoughts on this"))
        .tags(["reblog"]);

        let parent = builder.body.reblog.as_ref().unwrap();
        assert_eq!(parent.parent_tumblelog_uuid, "parent-uuid");
        assert_eq!(parent.parent_post_id, "123456");
        assert!(builder.body.content.is_some());
        assert_eq!(builder.body.content.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn test_create_npf_post_builder() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");
        let builder = CreatePostBuilder::new(client, blog)
            .add_block(crate::npf::ContentBlock::text("Hello"))
            .add_block(crate::npf::ContentBlock::image(
                "https://example.com/img.jpg",
            ))
            .tags(["npf", "modern"]);

        assert_eq!(builder.body.content.as_ref().unwrap().len(), 2);
        assert_eq!(builder.body.tags.unwrap(), ["npf", "modern"]);
    }

    #[test]
    fn test_create_post_with_image_upload() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");

        let media_source = MediaSource::from_bytes("image.jpg", vec![1, 2, 3, 4]);
        let builder = CreatePostBuilder::new(client, blog)
            .add_block(ContentBlock::text("Check out this image!"))
            .add_image(media_source)
            .tags(["photo"]);

        assert_eq!(builder.body.content.as_ref().unwrap().len(), 2);
        assert!(builder.body.uploads.contains("media_0"));
    }

    #[test]
    fn test_create_post_with_multiple_media() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");

        let img1 = MediaSource::from_bytes("image1.jpg", vec![1, 2, 3]);
        let img2 = MediaSource::from_bytes("image2.png", vec![4, 5, 6]);

        let builder = CreatePostBuilder::new(client, blog)
            .add_image(img1)
            .add_image(img2);

        assert_eq!(builder.body.content.as_ref().unwrap().len(), 2);
        assert!(builder.body.uploads.contains("media_0"));
        assert!(builder.body.uploads.contains("media_1"));
    }

    #[test]
    fn test_create_post_with_explicit_media_source() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");

        let media_source = MediaSource::from_bytes("custom.jpg", vec![1, 2, 3]);
        let builder = CreatePostBuilder::new(client, blog)
            .content(vec![
                ImageBlock::new(MediaObject::upload("custom_id").media_type("image/jpeg"))
                    .alt_text("Custom image")
                    .into(),
            ])
            .media_source("custom_id", media_source);

        assert_eq!(builder.body.content.as_ref().unwrap().len(), 1);
        assert!(builder.body.uploads.contains("custom_id"));
    }

    #[test]
    fn test_edit_post_with_image() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");

        let media_source = MediaSource::from_bytes("updated.jpg", vec![1, 2, 3]);
        let builder = EditPostBuilder::new(client, blog, "123456".into()).add_image(media_source);

        assert!(builder.body.content.is_some());
        assert_eq!(builder.body.content.as_ref().unwrap().len(), 1);
        assert!(builder.body.uploads.contains("media_0"));
    }

    #[test]
    fn test_media_source_mime_type_detection() {
        let jpg = MediaSource::from_bytes("test.jpg", vec![1, 2, 3]);
        assert_eq!(jpg.mime_type(), Some("image/jpeg"));

        let png = MediaSource::from_bytes("test.png", vec![1, 2, 3]);
        assert_eq!(png.mime_type(), Some("image/png"));

        let mp4 = MediaSource::from_bytes("video.mp4", vec![1, 2, 3]);
        assert_eq!(mp4.mime_type(), Some("video/mp4"));

        let unknown = MediaSource::from_bytes("file.xyz", vec![1, 2, 3]);
        assert_eq!(unknown.mime_type(), None);
    }

    #[test]
    fn test_media_source_custom_mime_type() {
        let source =
            MediaSource::from_bytes("data.bin", vec![1, 2, 3]).with_mime_type("application/custom");
        assert_eq!(source.mime_type(), Some("application/custom"));
    }

    #[test]
    fn test_create_post_with_audio() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");

        let media_source = MediaSource::from_bytes("song.mp3", vec![1, 2, 3, 4]);
        let builder = CreatePostBuilder::new(client, blog)
            .add_block(ContentBlock::text("Check out this track!"))
            .add_audio(media_source)
            .tags(["music"]);

        assert_eq!(builder.body.content.as_ref().unwrap().len(), 2);
        assert!(builder.body.uploads.contains("media_0"));
    }

    #[test]
    fn test_edit_post_with_audio() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let blog = BlogIdentifier::from("my-blog");

        let media_source = MediaSource::from_bytes("updated.mp3", vec![1, 2, 3]);
        let builder = EditPostBuilder::new(client, blog, "123456".into()).add_audio(media_source);

        assert!(builder.body.content.is_some());
        assert_eq!(builder.body.content.as_ref().unwrap().len(), 1);
        assert!(builder.body.uploads.contains("media_0"));
    }
}
