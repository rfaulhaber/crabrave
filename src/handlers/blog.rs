//! Blog-related API endpoints

use super::comma_list;
use crate::models::{Link, Links, PostId};
use crate::page::NextPage;
use crate::path::api_path;
use crate::text_enum::text_enum;
use crate::{
    Blog, BlogIdentifier, CrabError, CrabResult, Crabrave, EmptyResponse,
    handlers::{following::FollowingBuilder, likes::LikesBuilder},
    models::TumblrmartAccessories,
    npf::{ContentBlock, LayoutBlock},
};
use serde::{Deserialize, Deserializer, Serialize};

/// API for blog-related endpoints
///
/// Provides access to blog information, posts, followers, and other blog-specific operations.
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
/// // Get blog information
/// let blog = crab.blogs("staff").info().await?;
/// println!("Blog: {} - {}", blog.name, blog.title);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Blogs {
    client: Crabrave,
    identifier: BlogIdentifier,
}

impl Blogs {
    /// Creates a new Blogs API for the specified blog
    pub(crate) fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self { client, identifier }
    }

    /// Gets information about the blog
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder().consumer_key("key").build()?;
    /// let blog = crab.blogs("staff").info().await?;
    /// println!("Blog title: {}", blog.title);
    /// if let Some(posts) = blog.posts {
    ///     println!("Total posts: {posts}");
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn info(&self) -> CrabResult<Blog> {
        #[derive(Deserialize)]
        struct InfoResponse {
            blog: Blog,
        }

        let path = api_path(&["blog", self.identifier.as_str(), "info"])?;
        let response: InfoResponse = self.client.get_path(&path).await?;
        Ok(response.blog)
    }

    /// Gets the URL of the blog's avatar
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// use crabrave::handlers::blog::AvatarSize;
    ///
    /// # async fn example(crab: Crabrave) -> Result<(), crabrave::CrabError> {
    /// let url = crab.blogs("staff").avatar_url(AvatarSize::Px128).await?;
    /// println!("{url}");
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the blog doesn't exist or the request fails.
    pub async fn avatar_url(&self, size: AvatarSize) -> CrabResult<String> {
        self.client.get_avatar_url(&self.avatar_path(size)?).await
    }

    /// Downloads the blog's avatar
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// use crabrave::handlers::blog::AvatarSize;
    ///
    /// # async fn example(crab: Crabrave) -> Result<(), crabrave::CrabError> {
    /// let avatar = crab.blogs("staff").avatar(AvatarSize::Px128).await?;
    /// println!("{} bytes of {}", avatar.bytes.len(), avatar.content_type);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the blog doesn't exist or the request fails.
    pub async fn avatar(&self, size: AvatarSize) -> CrabResult<Avatar> {
        self.client.get_avatar(&self.avatar_path(size)?).await
    }

    fn avatar_path(&self, size: AvatarSize) -> CrabResult<String> {
        let size = size.pixels().to_string();
        api_path(&["blog", self.identifier.as_str(), "avatar", &size])
    }

    pub fn blocks(&self) -> BlocksBuilder {
        BlocksBuilder::new(self.client.clone(), self.identifier.clone())
    }

    pub async fn block_blog(
        &self,
        blog: impl Into<BlogIdentifier>,
    ) -> CrabResult<BlockBlogResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "blocks"])?;
        let blog_id: BlogIdentifier = blog.into();
        self.client
            .post_json(
                &path,
                &BlockBlogRequest::Blog {
                    blocked_tumblelog: blog_id.to_string(),
                },
            )
            .await
    }

    pub async fn block_with_post_id(
        &self,
        post_id: impl Into<PostId>,
    ) -> CrabResult<BlockBlogResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "blocks"])?;
        let post_id = post_id.into();
        self.client
            .post_json(&path, &BlockBlogRequest::Post { post_id })
            .await
    }

    /// Blocks several blogs at once
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::InvalidParameter`] if a blog identifier contains a
    /// comma, or an error if the request fails.
    pub async fn bulk_block(
        &self,
        blogs: impl IntoIterator<Item = impl Into<BlogIdentifier>>,
        force: bool,
    ) -> CrabResult<()> {
        let path = api_path(&["blog", self.identifier.as_str(), "blocks", "bulk"])?;
        let blogs: Vec<String> = blogs
            .into_iter()
            .map(|blog| blog.into().to_string())
            .collect();
        let blogs_str = comma_list("blog identifier", &blogs)?;

        self.client
            .post_json(
                &path,
                &BulkBlockRequest {
                    blocked_tumblelogs: blogs_str,
                    force,
                },
            )
            .await
            .map(EmptyResponse::discard)
    }

    /// Unblocks a specific blog
    ///
    /// Removes a block on the specified blog, allowing them to interact with your blog again.
    ///
    /// # Arguments
    ///
    /// * `blog` - The blog to unblock, specified by any blog identifier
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
    /// // Unblock a specific blog
    /// crab.blogs("my-blog").unblock("annoying-blog").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn unblock(&self, blog: impl Into<BlogIdentifier>) -> CrabResult<()> {
        let path = api_path(&["blog", self.identifier.as_str(), "blocks"])?;
        let blog_id: BlogIdentifier = blog.into();

        self.client
            .delete_with_query(
                &path,
                &serde_json::json!({ "blocked_tumblelog": blog_id.as_str() }),
            )
            .await
            .map(EmptyResponse::discard)
    }

    /// Clears all anonymous IP blocks
    ///
    /// Removes all blocks on anonymous users (users who interacted without being logged in).
    /// This is a bulk operation that clears ALL anonymous blocks at once.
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
    /// // Clear all anonymous blocks
    /// crab.blogs("my-blog").unblock_all_anonymous().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn unblock_all_anonymous(&self) -> CrabResult<()> {
        let path = api_path(&["blog", self.identifier.as_str(), "blocks"])?;

        self.client
            .delete_with_query(&path, &serde_json::json!({ "anonymous_only": true }))
            .await
            .map(EmptyResponse::discard)
    }

    /// Get this blog's likes
    pub fn likes(&self) -> LikesBuilder {
        LikesBuilder::blog(self.client.clone(), self.identifier.clone())
    }

    /// Get the blogs this blog follows
    pub fn following(&self) -> FollowingBuilder {
        FollowingBuilder::blog(self.client.clone(), self.identifier.clone())
    }

    pub fn followers(&self) -> FollowersBuilder {
        FollowersBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Checks whether another blog follows this one
    pub async fn followed_by(&self, blog: impl Into<BlogIdentifier>) -> CrabResult<bool> {
        #[derive(Deserialize)]
        struct FollowedByResponse {
            followed_by: bool,
        }

        let path = api_path(&["blog", self.identifier.as_str(), "followed_by"])?;
        let resp: FollowedByResponse = self
            .client
            .get_with_query(&path, &[("query", blog.into().as_str())])
            .await?;
        Ok(resp.followed_by)
    }

    /// Gets posts from the blog
    ///
    /// Returns a builder for configuring the posts request.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder().consumer_key("key").build()?;
    /// let posts = crab.blogs("staff")
    ///     .posts()
    ///     .limit(20)
    ///     .offset(0)
    ///     .send()
    ///     .await?;
    ///
    /// for post in posts.posts {
    ///     println!("Post: {}", post.id);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn posts(&self) -> PostsBuilder {
        PostsBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Gets queued posts for the blog
    ///
    /// Returns a builder for configuring the queue request.
    /// Requires OAuth authentication.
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
    /// let queued = crab.blogs("my-blog")
    ///     .queue()
    ///     .limit(10)
    ///     .send()
    ///     .await?;
    ///
    /// for post in queued.posts {
    ///     println!("Queued post: {}", post.id);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn queue(&self) -> QueueBuilder {
        QueueBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Reorders a post within the queue
    ///
    /// Moves a post to a new position in the queue.
    ///
    /// # Arguments
    ///
    /// * `post_id` - The ID of the post to move
    /// * `insert_after` - The ID of the post to insert after, or "0" to move to the first position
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
    /// // Move post 123456 to the first position
    /// crab.blogs("my-blog").reorder_queue("123456", "0").await?;
    ///
    /// // Move post 123456 to after post 789012
    /// crab.blogs("my-blog").reorder_queue("123456", "789012").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn reorder_queue(
        &self,
        post_id: impl Into<PostId>,
        insert_after: impl Into<PostId>,
    ) -> CrabResult<QueueActionResponse> {
        let path = api_path(&[
            "blog",
            self.identifier.as_str(),
            "posts",
            "queue",
            "reorder",
        ])?;
        let body = ReorderQueueRequest {
            post_id: post_id.into(),
            insert_after: insert_after.into(),
        };
        self.client.post_json(&path, &body).await
    }

    /// Shuffles the queue randomly
    ///
    /// Randomly reorders all posts in the queue.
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
    /// crab.blogs("my-blog").shuffle_queue().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn shuffle_queue(&self) -> CrabResult<QueueActionResponse> {
        let path = api_path(&[
            "blog",
            self.identifier.as_str(),
            "posts",
            "queue",
            "shuffle",
        ])?;
        self.client.post_json(&path, &serde_json::json!({})).await
    }

    /// Gets draft posts for the blog
    ///
    /// Returns a builder for configuring the drafts request.
    /// Requires OAuth authentication.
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
    /// let drafts = crab.blogs("my-blog")
    ///     .drafts()
    ///     .send()
    ///     .await?;
    ///
    /// for post in drafts.posts {
    ///     println!("Draft post: {}", post.id);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn drafts(&self) -> DraftsBuilder {
        DraftsBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Gets submission posts for the blog
    ///
    /// Returns a builder for configuring the submissions request.
    /// Requires OAuth authentication.
    ///
    /// Submissions are posts that have been submitted to your blog by other users
    /// for your consideration before publishing.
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
    /// let submissions = crab.blogs("my-blog")
    ///     .submissions()
    ///     .send()
    ///     .await?;
    ///
    /// for post in submissions.posts {
    ///     if let Some(author) = &post.post_author {
    ///         println!("Submission from: {}", author);
    ///     } else if let Some(anon_name) = &post.anonymous_name {
    ///         println!("Anonymous submission from: {}", anon_name);
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn submissions(&self) -> SubmissionBuilder {
        SubmissionBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Gets notifications for the blog
    ///
    /// Returns a builder for configuring the notifications request.
    /// Requires OAuth authentication.
    ///
    /// Notifications include likes, reblogs, follows, mentions, asks, and more.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # use crabrave::handlers::blog::NotificationType;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder()
    /// #     .consumer_key("key")
    /// #     .consumer_secret("secret")
    /// #     .access_token("token")
    /// #     .build()?;
    /// // Get all notifications
    /// let all_notifs = crab.blogs("my-blog")
    ///     .notifications()
    ///     .send()
    ///     .await?;
    ///
    /// // Get only likes and reblogs
    /// let filtered = crab.blogs("my-blog")
    ///     .notifications()
    ///     .types(vec![NotificationType::Like, NotificationType::ReblogNaked])
    ///     .rollups(false)
    ///     .send()
    ///     .await?;
    ///
    /// for notif in filtered.notifications {
    ///     println!("{} notification from {:?}", notif.notification_type, notif.from_tumblelog_name);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn notifications(&self) -> NotificationsBuilder {
        NotificationsBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Gets notes (interactions) for a specific post on the blog
    ///
    /// Returns a builder for configuring the notes request.
    /// Requires API key authentication.
    ///
    /// Notes include likes, reblogs, and replies on a specific post.
    /// Different modes allow filtering the type of notes returned.
    ///
    /// # Arguments
    ///
    /// * `post_id` - The ID of the post to fetch notes for
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # use crabrave::handlers::blog::NoteMode;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder()
    /// #     .consumer_key("key")
    /// #     .build()?;
    /// // Get all notes on a post
    /// let notes = crab.blogs("my-blog")
    ///     .notes("123456789")
    ///     .send()
    ///     .await?;
    ///
    /// if let Some(total) = notes.total_notes {
    ///     println!("Total notes: {total}");
    /// }
    ///
    /// // Get only likes
    /// let likes = crab.blogs("my-blog")
    ///     .notes("123456789")
    ///     .mode(NoteMode::Likes)
    ///     .send()
    ///     .await?;
    ///
    /// for note in likes.notes {
    ///     println!("{} liked this post", note.blog_name);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn notes(&self, post_id: impl Into<PostId>) -> NotesBuilder {
        NotesBuilder::new(self.client.clone(), self.identifier.clone(), post_id)
    }

    /// Gets custom pages for the blog
    ///
    /// Returns a builder for configuring the pages request.
    /// Requires OAuth authentication.
    ///
    /// Pages are static content sections on a blog, distinct from regular posts.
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
    /// let pages = crab.blogs("my-blog")
    ///     .pages()
    ///     .limit(10)
    ///     .send()
    ///     .await?;
    ///
    /// for page in pages.pages {
    ///     println!("Page: {} - {}", page.title, page.url);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn pages(&self) -> PagesBuilder {
        PagesBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Gets a specific custom page by name
    ///
    /// Requires OAuth authentication.
    ///
    /// # Arguments
    ///
    /// * `page_name` - The name/slug of the page to retrieve (e.g., "about", "contact")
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
    /// let page = crab.blogs("my-blog")
    ///     .page("about")
    ///     .await?;
    ///
    /// println!("Page: {} - {}", page.title, page.url);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn page(&self, page_name: impl AsRef<str>) -> CrabResult<BlogPage> {
        #[derive(Deserialize)]
        struct PageResponse {
            page: BlogPage,
        }

        let path = api_path(&[
            "blog",
            self.identifier.as_str(),
            "pages",
            page_name.as_ref(),
        ])?;
        let response: PageResponse = self.client.get_path(&path).await?;
        Ok(response.page)
    }

    /// Accesses operations for a specific post
    ///
    /// Returns a handler for performing operations on an individual post,
    /// such as fetching, editing, deleting, or muting.
    ///
    /// # Arguments
    ///
    /// * `id` - Post ID
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder().consumer_key("key").build()?;
    /// // Get a post
    /// let post = crab.blogs("staff").post("123456789").get().await?;
    ///
    /// // Delete a post
    /// crab.blogs("my-blog").post("123456").delete().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn post(&self, id: impl Into<PostId>) -> BlogPost {
        BlogPost::new(self.client.clone(), self.identifier.clone(), id.into())
    }

    /// Edits a post, keeping everything that you don't change
    ///
    /// Tumblr replaces the whole post on every edit, so this sends all of
    /// `post` back with your changes. That needs a complete post, such as one
    /// from [`post(id).get()`](Self::post). Lists can leave parts out, and then
    /// [`send`](crate::handlers::posts::EditPostBuilder::send) returns
    /// [`CrabError::InvalidParameter`] without changing the post.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example(crab: Crabrave) -> Result<(), crabrave::CrabError> {
    /// let blog = crab.blogs("my-blog");
    /// let post = blog.post("123456").get().await?;
    /// blog.edit_from(&post).tags(["rust", "art"]).send().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn edit_from(&self, post: &Post) -> crate::handlers::posts::EditPostBuilder {
        crate::handlers::posts::EditPostBuilder::from_post(
            self.client.clone(),
            self.identifier.clone(),
            post,
        )
    }

    /// Creates a new post on this blog
    ///
    /// Returns a builder for creating a post using NPF (Neue Post Format).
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
    /// let post = crab.blogs("my-blog")
    ///     .create_post()
    ///     .add_block(ContentBlock::text("Hello World!"))
    ///     .add_image(MediaSource::from_path("/path/to/image.jpg")?)
    ///     .tags(vec!["rust", "programming"])
    ///     .send()
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn create_post(&self) -> crate::handlers::posts::CreatePostBuilder {
        crate::handlers::posts::CreatePostBuilder::new(self.client.clone(), self.identifier.clone())
    }

    /// Reblogs a post to this blog
    ///
    /// Returns a builder for reblogging a post with optional comments and tags.
    ///
    /// # Arguments
    ///
    /// * `parent_tumblelog_uuid` - UUID of the blog that owns the post being reblogged
    /// * `id` - Post ID to reblog
    /// * `reblog_key` - Reblog key from the original post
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
    /// crab.blogs("my-blog")
    ///     .reblog("parent-blog-uuid", "123456", "reblogkey")
    ///     .comment("Great post!")
    ///     .tags(vec!["reblog"])
    ///     .send()
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn reblog(
        &self,
        parent_tumblelog_uuid: impl Into<String>,
        id: impl Into<PostId>,
        reblog_key: impl Into<String>,
    ) -> crate::handlers::posts::ReblogBuilder {
        crate::handlers::posts::ReblogBuilder::new(
            self.client.clone(),
            self.identifier.clone(),
            parent_tumblelog_uuid.into(),
            id.into(),
            reblog_key.into(),
        )
    }
}

/// A downloaded avatar
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Avatar {
    /// MIME type of the image, such as `image/png`
    pub content_type: String,
    /// The image file
    pub bytes: Vec<u8>,
}

/// Width and height of an avatar, limited to the sizes that Tumblr offers
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AvatarSize {
    /// 16 pixels
    Px16,
    /// 24 pixels
    Px24,
    /// 30 pixels
    Px30,
    /// 40 pixels
    Px40,
    /// 48 pixels
    Px48,
    /// 64 pixels, which is Tumblr's default
    #[default]
    Px64,
    /// 96 pixels
    Px96,
    /// 128 pixels
    Px128,
    /// 512 pixels
    Px512,
}

impl AvatarSize {
    /// Returns the width and height in pixels
    pub fn pixels(self) -> u16 {
        match self {
            Self::Px16 => 16,
            Self::Px24 => 24,
            Self::Px30 => 30,
            Self::Px40 => 40,
            Self::Px48 => 48,
            Self::Px64 => 64,
            Self::Px96 => 96,
            Self::Px128 => 128,
            Self::Px512 => 512,
        }
    }
}

text_enum! {
    /// State of a post
    pub enum PostState {
        /// Visible to everyone
        Published = "published",
        /// Waiting in the blog's queue, or scheduled
        ///
        /// Tumblr spells this `queue` in requests and `queued` in responses.
        Queue = "queue" | "queued",
        /// Saved as a draft
        Draft = "draft",
        /// Published, but visible only to the blog's members
        Private = "private",
        /// Submitted to the blog and not approved yet
        Unapproved = "unapproved",
    }
}

/// Writes a post's state as responses spell it, so that a post turns back into
/// the JSON it was read from.
fn serialize_response_state<S: serde::Serializer>(
    state: &Option<PostState>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match state {
        Some(PostState::Queue) => serializer.serialize_str("queued"),
        state => state.serialize(serializer),
    }
}

text_enum! {
    /// Type of a post
    pub enum PostType {
        /// Text post
        Text = "text",
        /// Quote
        Quote = "quote",
        /// Link
        Link = "link",
        /// Answered ask
        Answer = "answer",
        /// Video
        Video = "video",
        /// Audio
        Audio = "audio",
        /// Photo or photo set
        Photo = "photo",
        /// Chat transcript
        Chat = "chat",
        /// Post made of content blocks, whatever they contain
        ///
        /// Only appears in responses. It isn't a type to filter by.
        Blocks = "blocks",
    }
}

/// Sort order for posts returned by [`PostsBuilder`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SortOrder {
    /// Newest posts first (the default)
    Desc,
    /// Oldest posts first
    Asc,
}

impl SortOrder {
    /// Returns the string representation used in API requests
    pub fn as_str(&self) -> &'static str {
        match self {
            SortOrder::Desc => "desc",
            SortOrder::Asc => "asc",
        }
    }
}

impl std::fmt::Display for SortOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Post body format requested by [`PostsBuilder`], as an alternative to HTML
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PostFilter {
    /// Plain text, HTML stripped
    Text,
    /// Content in the format the user originally entered it
    Raw,
}

impl PostFilter {
    /// Returns the string representation used in API requests
    pub fn as_str(&self) -> &'static str {
        match self {
            PostFilter::Text => "text",
            PostFilter::Raw => "raw",
        }
    }
}

impl std::fmt::Display for PostFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Tag filter for [`PostsQuery`]
///
/// One field for both setters, because `tag=a` and `tag[0]=b` in the same
/// request would conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TagFilter {
    /// Sent as a bare `tag` key
    One(String),
    /// Posts must carry every tag; sent as indexed `tag[N]` keys
    All(Vec<String>),
}

/// Query parameters for fetching blog posts
///
/// Serialized by hand via [`PostsQuery::to_pairs`] rather than derived: the
/// `tags` filter needs indexed `tag[0]=…&tag[1]=…` keys, which a struct's
/// derived `Serialize` has no way to produce.
#[derive(Debug, Clone, Default)]
struct PostsQuery {
    /// Maximum number of posts to return (API max: 20, default: 20)
    limit: Option<u32>,

    /// Post offset for pagination
    offset: Option<u64>,

    /// Filter by post type (text, photo, quote, link, chat, audio, video)
    post_type: Option<PostType>,

    /// Filter by tag
    tag: Option<TagFilter>,

    /// Return posts before this timestamp (Unix time)
    before: Option<i64>,

    /// Return posts after this timestamp (Unix time)
    after: Option<i64>,

    /// Return posts in NPF format.
    npf: Option<bool>,

    /// Sort order ("desc"/"asc")
    sort: Option<SortOrder>,

    /// Post format other than HTML ("text"/"raw")
    filter: Option<PostFilter>,

    /// Whether to include the various `reblogged_*` fields
    reblog_info: Option<bool>,

    /// Whether to include note count and note metadata
    notes_info: Option<bool>,
}

impl PostsQuery {
    /// Builds the request's query pairs.
    ///
    /// Tumblr's repeated bare-key form (`tag=a&tag=b`) is last-wins
    /// server-side — silently wrong rather than an error — so multi-tag
    /// filtering needs the indexed `tag[0]=a&tag[1]=b` form instead (verified
    /// against the live API 2026-07-31).
    fn to_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        if let Some(v) = self.limit {
            pairs.push(("limit".to_string(), v.to_string()));
        }
        if let Some(v) = self.offset {
            pairs.push(("offset".to_string(), v.to_string()));
        }
        if let Some(v) = &self.post_type {
            pairs.push(("type".to_string(), v.to_string()));
        }
        match &self.tag {
            Some(TagFilter::One(tag)) => pairs.push(("tag".to_string(), tag.clone())),
            Some(TagFilter::All(tags)) => push_indexed(&mut pairs, "tag", tags),
            None => {}
        }
        if let Some(v) = self.before {
            pairs.push(("before".to_string(), v.to_string()));
        }
        if let Some(v) = self.after {
            pairs.push(("after".to_string(), v.to_string()));
        }
        if let Some(v) = self.npf {
            pairs.push(("npf".to_string(), v.to_string()));
        }
        if let Some(v) = self.sort {
            pairs.push(("sort".to_string(), v.as_str().to_string()));
        }
        if let Some(v) = self.filter {
            pairs.push(("filter".to_string(), v.as_str().to_string()));
        }
        if let Some(v) = self.reblog_info {
            pairs.push(("reblog_info".to_string(), v.to_string()));
        }
        if let Some(v) = self.notes_info {
            pairs.push(("notes_info".to_string(), v.to_string()));
        }
        pairs
    }
}

/// Appends `key[0]=v0&key[1]=v1&…` pairs for a multi-value query parameter.
///
/// Several Tumblr endpoints accept array parameters only in this indexed
/// form — the comma-joined and repeated-bare-key forms are silently ignored
/// or last-wins server-side (verified against the live API 2026-07-31).
fn push_indexed(pairs: &mut Vec<(String, String)>, key: &str, values: &[String]) {
    for (i, v) in values.iter().enumerate() {
        pairs.push((format!("{key}[{i}]"), v.clone()));
    }
}

/// Builder for querying blog posts
///
/// This builder allows you to configure various parameters for fetching posts
/// from a blog before sending the request.
///
/// Posts are always returned in NPF (Neue Post Format) with structured content blocks.
pub struct PostsBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: PostsQuery,
    next: NextPage,
}

impl PostsBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: PostsQuery::default(),
            next: NextPage::default(),
        }
    }

    /// Sets the number of posts to return (max 20, default 20)
    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    /// Sets the post offset for pagination
    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Filters posts by type
    pub fn post_type(mut self, post_type: PostType) -> Self {
        self.query.post_type = Some(post_type);
        self
    }

    /// Filters posts by a single tag
    ///
    /// Replaces any filter set by an earlier `tag` or [`tags`](Self::tags) call.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.query.tag = Some(TagFilter::One(tag.into()));
        self
    }

    /// Filters posts by multiple tags (AND semantics — a post must carry all
    /// of them to match)
    ///
    /// Tumblr enforces a server-side maximum of 4 tags per request; this is
    /// not validated client-side. Sent on the wire as indexed `tag[0]`,
    /// `tag[1]`, … keys.
    ///
    /// Replaces any filter set by an earlier `tags` or [`tag`](Self::tag) call.
    pub fn tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.query.tag = Some(TagFilter::All(tags.into_iter().map(Into::into).collect()));
        self
    }

    /// Returns posts before this timestamp (Unix time)
    ///
    /// Cannot be combined with [`offset`](Self::offset).
    pub fn before(mut self, timestamp: i64) -> Self {
        self.query.before = Some(timestamp);
        self
    }

    /// Returns posts after this timestamp (Unix time)
    ///
    /// Best paired with `sort(SortOrder::Asc)` when paginating forward
    /// through a blog's history.
    pub fn after(mut self, timestamp: i64) -> Self {
        self.query.after = Some(timestamp);
        self
    }

    /// Sets the sort order for returned posts (`desc`, newest first, is the
    /// default)
    pub fn sort(mut self, sort: SortOrder) -> Self {
        self.query.sort = Some(sort);
        self
    }

    /// Requests posts in a format other than HTML: `Text` (plain text, HTML
    /// stripped) or `Raw` (as the user originally entered it)
    pub fn filter(mut self, filter: PostFilter) -> Self {
        self.query.filter = Some(filter);
        self
    }

    /// Includes the various `reblogged_*` fields on each post
    pub fn reblog_info(mut self, reblog_info: bool) -> Self {
        self.query.reblog_info = Some(reblog_info);
        self
    }

    /// Includes note count and note metadata on each post
    pub fn notes_info(mut self, notes_info: bool) -> Self {
        self.query.notes_info = Some(notes_info);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.offset = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the posts in NPF format
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::InvalidParameter`] if both
    /// [`before`](Self::before) and [`offset`](Self::offset) are set, which
    /// the API does not support.
    ///
    /// Also returns an error if:
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(mut self) -> CrabResult<PostsResponse> {
        if self.query.before.is_some() && self.query.offset.is_some() {
            return Err(CrabError::InvalidParameter(
                "before and offset are mutually exclusive".to_string(),
            ));
        }

        // Always request NPF format
        self.query.npf = Some(true);
        let path = api_path(&["blog", self.identifier.as_str(), "posts"])?;
        self.client
            .get_page(&path, &self.query.to_pairs(), self.next)
            .await
    }
}

/// Query parameters for fetching queued posts
#[derive(Debug, Clone, Serialize, Default)]
struct QueueQuery {
    /// Maximum number of posts to return (1-20, default: 20)
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,

    /// Post number to start at (default: 0)
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u64>,

    /// Post format other than HTML
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<PostFilter>,

    /// Return posts in NPF format
    #[serde(skip_serializing_if = "Option::is_none")]
    npf: Option<bool>,
}

/// Builder for querying a blog's post queue
///
/// This builder allows you to configure various parameters for fetching queued posts
/// from a blog before sending the request.
///
/// Posts are always returned in NPF (Neue Post Format) with structured content blocks.
pub struct QueueBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: QueueQuery,
    next: NextPage,
}

impl QueueBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: QueueQuery::default(),
            next: NextPage::default(),
        }
    }

    /// Sets the number of posts to return (1-20, default 20)
    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    /// Sets the post offset for pagination (default 0)
    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Requests posts in a format other than HTML
    pub fn filter(mut self, filter: PostFilter) -> Self {
        self.query.filter = Some(filter);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.offset = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the queued posts in NPF format
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid or missing
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(mut self) -> CrabResult<QueueResponse> {
        // Always request NPF format
        self.query.npf = Some(true);
        let path = api_path(&["blog", self.identifier.as_str(), "posts", "queue"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

/// Response from the queue endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QueueResponse {
    /// List of queued posts
    pub posts: Vec<Post>,
    /// Pagination cursors
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

/// Request body for reordering a post in the queue
#[derive(Debug, Clone, Serialize)]
struct ReorderQueueRequest {
    /// The ID of the post to move
    post_id: PostId,
    /// The ID of the post to insert after (use "0" for first position)
    insert_after: PostId,
}

/// Response from queue reorder/shuffle operations
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QueueActionResponse {
    /// Success status (may not always be present)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success: Option<bool>,
}

/// Query parameters for fetching draft posts
#[derive(Debug, Clone, Serialize, Default)]
struct DraftsQuery {
    /// Return posts that have appeared before this ID
    #[serde(skip_serializing_if = "Option::is_none")]
    before_id: Option<PostId>,

    /// Post format other than HTML
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<PostFilter>,

    /// Return posts in NPF format
    #[serde(skip_serializing_if = "Option::is_none")]
    npf: Option<bool>,
}

/// Builder for querying a blog's draft posts
///
/// This builder allows you to configure various parameters for fetching draft posts
/// from a blog before sending the request.
///
/// Posts are always returned in NPF (Neue Post Format) with structured content blocks.
pub struct DraftsBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: DraftsQuery,
    next: NextPage,
}

impl DraftsBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: DraftsQuery::default(),
            next: NextPage::default(),
        }
    }

    /// Return posts that have appeared before this ID
    ///
    /// Use this for pagination through draft posts.
    pub fn before_id(mut self, id: impl Into<PostId>) -> Self {
        self.query.before_id = Some(id.into());
        self
    }

    /// Requests posts in a format other than HTML
    pub fn filter(mut self, filter: PostFilter) -> Self {
        self.query.filter = Some(filter);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.before_id = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the draft posts in NPF format
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid or missing
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(mut self) -> CrabResult<DraftsResponse> {
        // Always request NPF format
        self.query.npf = Some(true);
        let path = api_path(&["blog", self.identifier.as_str(), "posts", "draft"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

/// Response from the drafts endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DraftsResponse {
    /// List of draft posts
    pub posts: Vec<Post>,
    /// Pagination cursors
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

/// Query parameters for fetching submission posts
#[derive(Debug, Clone, Serialize, Default)]
struct SubmissionQuery {
    /// Post number to start at (default: 0)
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u64>,

    /// Post format other than HTML
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<PostFilter>,

    /// Return posts in NPF format
    #[serde(skip_serializing_if = "Option::is_none")]
    npf: Option<bool>,
}

/// Builder for querying a blog's submission posts
///
/// This builder allows you to configure various parameters for fetching submission posts
/// from a blog before sending the request.
///
/// Posts are always returned in NPF (Neue Post Format) with structured content blocks.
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
/// let submissions = crab.blogs("my-blog")
///     .submissions()
///     .offset(10)
///     .send()
///     .await?;
///
/// for post in submissions.posts {
///     println!("Submission from: {:?}", post.post_author);
/// }
/// # Ok(())
/// # }
/// ```
pub struct SubmissionBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: SubmissionQuery,
    next: NextPage,
}

impl SubmissionBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: SubmissionQuery::default(),
            next: NextPage::default(),
        }
    }

    /// Sets the post offset for pagination (default 0)
    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Requests posts in a format other than HTML
    pub fn filter(mut self, filter: PostFilter) -> Self {
        self.query.filter = Some(filter);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.offset = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the submission posts in NPF format
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid or missing (OAuth required)
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(mut self) -> CrabResult<SubmissionResponse> {
        // Always request NPF format
        self.query.npf = Some(true);
        let path = api_path(&["blog", self.identifier.as_str(), "posts", "submission"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

/// Response from the submissions endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SubmissionResponse {
    /// List of submission posts
    pub posts: Vec<Post>,
    /// Pagination cursors
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

text_enum! {
    /// Kind of notification
    ///
    /// Tumblr's published list and what its live feed sends diverge, which is why
    /// mentions have two variants each.
    pub enum NotificationType {
        /// A like on your post
        Like = "like",
        /// A reply on your post
        Reply = "reply",
        /// A new follower
        Follow = "follow",
        /// A mention of the blog in a post body (`user_mention`).
        ///
        /// Undocumented, but this is the string Tumblr's live activity feed actually emits
        /// for an in-post mention (verified empirically 2026-07-01) — not the documented
        /// [`MentionInPost`](Self::MentionInPost). Here `from_tumblelog_name` (the mentioning
        /// blog) and `target_tumblelog_name` (the post owner) are the same.
        UserMention = "user_mention",
        /// A mention of the blog in a reply/note on a post (`note_mention`).
        ///
        /// Undocumented, but this is what the live feed emits for a reply/note mention
        /// (verified empirically 2026-07-01) — not the documented
        /// [`MentionInReply`](Self::MentionInReply). The mentioned post belongs to
        /// `target_tumblelog_name`, which differs from the actor in `from_tumblelog_name`
        /// when the mention is in a reply on *another* blog's post.
        NoteMention = "note_mention",
        /// In-post mention as named in Tumblr's published API docs (`mention_in_post`).
        ///
        /// Kept because it is the documented name, but the live feed emits the undocumented
        /// [`UserMention`](Self::UserMention) instead; this string was not observed on any
        /// notification (2026-07-01).
        MentionInPost = "mention_in_post",
        /// In-reply mention as named in Tumblr's published API docs (`mention_in_reply`).
        ///
        /// Kept because it is the documented name, but the live feed emits the undocumented
        /// [`NoteMention`](Self::NoteMention) instead; this string was not observed on any
        /// notification (2026-07-01).
        MentionInReply = "mention_in_reply",
        /// A reblog of your post, without commentary
        ReblogNaked = "reblog_naked",
        /// A reblog of your post, with commentary
        ReblogWithContent = "reblog_with_content",
        /// A new ask
        Ask = "ask",
        /// An answer to an ask that you sent
        AnsweredAsk = "answered_ask",
        /// A new member of your group blog
        NewGroupBlogMember = "new_group_blog_member",
        /// A post that uses content from yours
        PostAttribution = "post_attribution",
        /// A flagged post of yours
        PostFlagged = "post_flagged",
        /// An accepted appeal
        PostAppealAccepted = "post_appeal_accepted",
        /// A rejected appeal
        PostAppealRejected = "post_appeal_rejected",
        /// A post that Tumblr thinks you missed
        WhatYouMissed = "what_you_missed",
        /// A reply to, or reblog with a comment of, a post that you watch
        ConversationalNote = "conversational_note",
        /// A reblog of your post (observed on the live API; undocumented)
        Reblog = "reblog",
        /// A milestone reached by a post (observed on the live API; undocumented)
        MilestonePost = "milestone_post",
    }
}

/// Represents a Tumblr notification/activity item
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Notification {
    /// Unique identifier for this notification
    pub id: String,
    /// Type of notification
    #[serde(rename = "type")]
    pub notification_type: NotificationType,
    /// Unix epoch timestamp when the notification occurred
    pub timestamp: i64,
    /// Whether this notification is unread
    #[serde(default)]
    pub unread: bool,
    /// The post ID this notification is about (if applicable)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_post_id: Option<PostId>,
    /// The blog name that triggered this notification
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_tumblelog_name: Option<String>,
    /// Additional context about the notification (varies by type)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_tumblelog_name: Option<String>,
    /// Media objects associated with the notification
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<serde_json::Value>,
    /// Summary text for the notification
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The relevant post's ID, for reblog and reply notifications
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_id: Option<PostId>,
    /// Tags used in a reblog, for reblog notifications
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_tags: Vec<String>,
    /// Summary of the added content, for reblogs with commentary
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added_text: Option<String>,
    /// The text of the reply, for reply notifications
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_text: Option<String>,
}

/// Response from the notifications endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NotificationsResponse {
    /// List of notifications
    pub notifications: Vec<Notification>,
    /// Pagination links
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

/// Query parameters for fetching notifications
///
/// Serialized by hand via [`NotificationsQuery::to_pairs`] rather than
/// derived: `types` and `omit_post_ids` need indexed `key[0]=…&key[1]=…`
/// keys, which a struct's derived `Serialize` has no way to produce.
#[derive(Debug, Clone, Default)]
struct NotificationsQuery {
    /// Return notifications before this Unix epoch timestamp
    before: Option<i64>,

    /// Whether to consolidate similar activity items (default: true)
    rollups: Option<bool>,

    /// Filter by notification types, sent as indexed `types[N]` keys
    types: Option<Vec<String>>,

    /// Post IDs to exclude from results, sent as indexed `omit_post_ids[N]` keys
    omit_post_ids: Option<Vec<String>>,
}

impl NotificationsQuery {
    /// Builds the request's query pairs.
    ///
    /// The comma-joined form Tumblr's docs otherwise suggest for array
    /// parameters (`types=like,follow`) is silently ignored server-side for
    /// both `types` and `omit_post_ids`; only the indexed form works
    /// (verified against the live API 2026-07-31).
    fn to_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        if let Some(v) = self.before {
            pairs.push(("before".to_string(), v.to_string()));
        }
        if let Some(v) = self.rollups {
            pairs.push(("rollups".to_string(), v.to_string()));
        }
        if let Some(types) = &self.types {
            push_indexed(&mut pairs, "types", types);
        }
        if let Some(ids) = &self.omit_post_ids {
            push_indexed(&mut pairs, "omit_post_ids", ids);
        }
        pairs
    }
}

/// Builder for querying a blog's notifications
///
/// This builder allows you to configure various parameters for fetching notifications
/// from a blog before sending the request.
///
/// # Example
///
/// ```no_run
/// # use crabrave::Crabrave;
/// # use crabrave::handlers::blog::NotificationType;
/// # async fn example() -> Result<(), crabrave::CrabError> {
/// # let crab = Crabrave::builder()
/// #     .consumer_key("key")
/// #     .consumer_secret("secret")
/// #     .access_token("token")
/// #     .build()?;
/// let notifications = crab.blogs("my-blog")
///     .notifications()
///     .types(vec![NotificationType::Like, NotificationType::ReblogNaked])
///     .send()
///     .await?;
///
/// for notif in notifications.notifications {
///     println!("{}: {} from {:?}", notif.notification_type, notif.id, notif.from_tumblelog_name);
/// }
/// # Ok(())
/// # }
/// ```
pub struct NotificationsBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: NotificationsQuery,
    next: NextPage,
}

impl NotificationsBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: NotificationsQuery::default(),
            next: NextPage::default(),
        }
    }

    /// Return notifications before this Unix epoch timestamp
    ///
    /// Use this for pagination through notifications.
    pub fn before(mut self, timestamp: i64) -> Self {
        self.query.before = Some(timestamp);
        self
    }

    /// Whether to consolidate similar activity items
    ///
    /// When true (the default), similar notifications may be grouped together.
    /// Set to false to get individual notifications.
    pub fn rollups(mut self, rollups: bool) -> Self {
        self.query.rollups = Some(rollups);
        self
    }

    /// Filter notifications by type
    ///
    /// Sets the `types` query parameter to request only the given types, sent
    /// on the wire as indexed keys (`types[0]=like&types[1]=follow`, …).
    ///
    /// # Note
    ///
    /// An earlier probe using the comma-joined form (`types=like,follow`)
    /// concluded Tumblr ignored this filter outright; that turned out to be
    /// an artifact of the encoding rather than the filter itself — the
    /// indexed form correctly restricts the results (verified empirically
    /// 2026-07-31).
    pub fn types(mut self, types: impl IntoIterator<Item = NotificationType>) -> Self {
        self.query.types = Some(types.into_iter().map(|t| t.to_string()).collect());
        self
    }

    /// Exclude notifications about specific posts
    ///
    /// Notifications about these post IDs will not be returned. Sent on the
    /// wire as indexed keys (`omit_post_ids[0]=…&omit_post_ids[1]=…`, …) —
    /// Tumblr silently ignores the comma-joined form (verified empirically
    /// 2026-07-31).
    pub fn omit_post_ids(mut self, post_ids: impl IntoIterator<Item = impl Into<PostId>>) -> Self {
        self.query.omit_post_ids = Some(post_ids.into_iter().map(|id| id.into().into()).collect());
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.before = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the notifications
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid or missing (OAuth required)
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(self) -> CrabResult<NotificationsResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "notifications"])?;
        self.client
            .get_page(&path, &self.query.to_pairs(), self.next)
            .await
    }
}

/// Response formatting modes for the notes endpoint
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum NoteMode {
    /// Returns all notes in reverse chronological order (default)
    #[default]
    All,
    /// Returns only like interactions
    Likes,
    /// Returns replies and reblogs with commentary; other notes in rollup_notes
    Conversation,
    /// Returns only likes and reblogs
    Rollup,
    /// Returns only reblog notes, each including a tags array
    ReblogsWithTags,
}

impl NoteMode {
    /// Returns the string representation used in API requests
    pub fn as_str(&self) -> &'static str {
        match self {
            NoteMode::All => "all",
            NoteMode::Likes => "likes",
            NoteMode::Conversation => "conversation",
            NoteMode::Rollup => "rollup",
            NoteMode::ReblogsWithTags => "reblogs_with_tags",
        }
    }
}

impl std::fmt::Display for NoteMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

text_enum! {
    /// Kind of note on a post
    pub enum NoteType {
        /// A like
        Like = "like",
        /// A reblog, with or without a comment
        Reblog = "reblog",
        /// A reply
        Reply = "reply",
    }
}

/// Represents a note (interaction) on a Tumblr post
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Note {
    /// Type of interaction
    #[serde(rename = "type")]
    pub note_type: NoteType,
    /// Unix epoch timestamp of the interaction
    ///
    /// `conversation` mode returns this with sub-second precision as a JSON
    /// float rather than the whole-second integer every other mode uses.
    #[serde(deserialize_with = "deserialize_timestamp_truncating")]
    pub timestamp: i64,
    /// Name of the interacting blog
    pub blog_name: String,
    /// Unique identifier of the interacting blog
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog_uuid: Option<String>,
    /// URL of the interacting blog
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog_url: Option<String>,
    /// Whether the requesting user follows this blog
    #[serde(skip_serializing_if = "Option::is_none")]
    pub followed: Option<bool>,
    /// Shape of the blog's avatar (square or circle)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_shape: Option<String>,
    /// Post ID for reblog notes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_id: Option<PostId>,
    /// Reblog parent blog name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblog_parent_blog_name: Option<String>,
    /// Reply text for reply notes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_text: Option<String>,
    /// Formatted reply text (HTML)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatting: Option<Vec<serde_json::Value>>,
    /// Whether the authenticated user can block this note's author
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_block: Option<bool>,
    /// Tags added in reblog (for reblogs_with_tags mode)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Added text in reblog
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added_text: Option<String>,
}

/// Deserializes a Unix timestamp as whole seconds, truncating away any
/// sub-second precision.
///
/// `notes` in `conversation` mode returns `timestamp` as a JSON float
/// (e.g. `1785113047.762693`) instead of the integer every other mode uses.
fn deserialize_timestamp_truncating<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrFloat {
        Int(i64),
        Float(f64),
    }

    let value = IntOrFloat::deserialize(deserializer)?;
    Ok(match value {
        IntOrFloat::Int(i) => i,
        IntOrFloat::Float(f) => f as i64,
    })
}

/// Aggregated group of notes collapsed out of the primary array
/// (`conversation` mode)
///
/// Conversation mode returns commentary notes in `notes` and collapses the
/// rest (likes, plain reblogs) into rollup groups, each carrying its own
/// aggregate counts and a sample of the collapsed notes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RollupNoteGroup {
    /// Sample of the notes collapsed into this group
    #[serde(default)]
    pub notes: Vec<Note>,
    /// Total notes collapsed into this group
    #[serde(default)]
    pub total_notes: u64,
    /// Total likes collapsed into this group
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_likes: Option<u64>,
    /// Total reblogs collapsed into this group
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_reblogs: Option<u64>,
}

/// Response from the notes endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NotesResponse {
    /// List of notes
    pub notes: Vec<Note>,
    /// Groups of notes excluded from the primary array (conversation mode
    /// only)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rollup_notes: Vec<RollupNoteGroup>,
    /// Total note count, when the API reports one
    ///
    /// `reblogs_with_tags` mode omits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_notes: Option<u64>,
    /// Total likes count (conversation mode)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_likes: Option<u64>,
    /// Total reblogs count (conversation mode)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_reblogs: Option<u64>,
    /// Pagination links
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

/// Query parameters for fetching notes
#[derive(Debug, Clone, Serialize)]
struct NotesQuery {
    /// Post ID to fetch notes for (required)
    id: PostId,

    /// Response formatting mode
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<String>,

    /// Fetch notes created before this timestamp
    #[serde(skip_serializing_if = "Option::is_none")]
    before_timestamp: Option<i64>,
}

/// Builder for querying notes on a blog post
///
/// This builder allows you to configure various parameters for fetching notes
/// (interactions like likes, reblogs, and replies) on a specific post.
///
/// # Example
///
/// ```no_run
/// # use crabrave::Crabrave;
/// # use crabrave::handlers::blog::NoteMode;
/// # async fn example() -> Result<(), crabrave::CrabError> {
/// # let crab = Crabrave::builder()
/// #     .consumer_key("key")
/// #     .build()?;
/// // Get all notes on a post
/// let notes = crab.blogs("my-blog")
///     .notes("123456789")
///     .send()
///     .await?;
///
/// if let Some(total) = notes.total_notes {
///     println!("Total notes: {total}");
/// }
///
/// // Get only likes
/// let likes = crab.blogs("my-blog")
///     .notes("123456789")
///     .mode(NoteMode::Likes)
///     .send()
///     .await?;
///
/// // Get reblogs with their tags
/// let reblogs = crab.blogs("my-blog")
///     .notes("123456789")
///     .mode(NoteMode::ReblogsWithTags)
///     .send()
///     .await?;
///
/// for note in reblogs.notes {
///     println!("{} reblogged with tags: {:?}", note.blog_name, note.tags);
/// }
/// # Ok(())
/// # }
/// ```
pub struct NotesBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: NotesQuery,
    next: NextPage,
}

impl NotesBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier, post_id: impl Into<PostId>) -> Self {
        Self {
            client,
            identifier,
            query: NotesQuery {
                id: post_id.into(),
                mode: None,
                before_timestamp: None,
            },
            next: NextPage::default(),
        }
    }

    /// Sets the response formatting mode
    ///
    /// - `All` (default): Returns all notes in reverse chronological order
    /// - `Likes`: Returns only like interactions
    /// - `Conversation`: Returns replies and reblogs with commentary
    /// - `Rollup`: Returns only likes and reblogs
    /// - `ReblogsWithTags`: Returns only reblogs, each including tags
    pub fn mode(mut self, mode: NoteMode) -> Self {
        self.query.mode = Some(mode.to_string());
        self
    }

    /// Fetch notes created before this Unix timestamp
    ///
    /// Use this for pagination through notes. In "conversation" mode,
    /// this should be in microseconds; otherwise in seconds.
    pub fn before(mut self, timestamp: i64) -> Self {
        self.query.before_timestamp = Some(timestamp);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.before_timestamp = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the notes
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The post doesn't exist
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(self) -> CrabResult<NotesResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "notes"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

/// Query parameters for fetching blog pages
#[derive(Debug, Clone, Serialize, Default)]
struct PagesQuery {
    /// Maximum number of pages to return (1-20)
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,

    /// Page offset for pagination
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u64>,
}

/// Builder for querying a blog's custom pages
///
/// This builder allows you to configure various parameters for fetching pages
/// from a blog before sending the request.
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
/// let pages = crab.blogs("my-blog")
///     .pages()
///     .limit(10)
///     .offset(5)
///     .send()
///     .await?;
///
/// for page in pages.pages {
///     println!("Page: {} at {}", page.title, page.url);
/// }
/// # Ok(())
/// # }
/// ```
pub struct PagesBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: PagesQuery,
    next: NextPage,
}

impl PagesBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: PagesQuery::default(),
            next: NextPage::default(),
        }
    }

    /// Sets the number of pages to return (1-20)
    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    /// Sets the page offset for pagination
    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.offset = None;
        self.next = NextPage::from(link);
        self
    }

    /// Sends the request and returns the pages
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Authentication is invalid or missing (OAuth required)
    /// - The blog doesn't exist
    /// - Network request fails
    /// - API returns an error
    pub async fn send(self) -> CrabResult<PagesResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "pages"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

/// Response from the pages endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PagesResponse {
    /// List of custom pages
    pub pages: Vec<BlogPage>,
    /// Pagination cursors
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

/// Represents a custom page on a Tumblr blog
///
/// Pages are static content sections distinct from regular posts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BlogPage {
    /// Page title
    pub title: String,
    /// Page body content (HTML)
    pub body: String,
    /// Full URL to the page
    pub url: String,
    /// Unix timestamp when the page was last updated
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<i64>,
}

/// Response from the posts endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PostsResponse {
    /// List of posts
    pub posts: Vec<Post>,
    /// Total number of posts in the blog, when the API reports one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_posts: Option<u64>,
    /// Information about the blog (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<Blog>,
    /// Pagination cursors
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

/// Represents a Tumblr post in NPF (Neue Post Format)
///
/// This struct captures all fields from the Tumblr API response when using NPF mode.
/// NPF provides structured content blocks instead of legacy HTML.
///
/// Fields about the user, such as [`liked`](Self::liked) and
/// [`can_reply`](Self::can_reply), can be `None` when nobody is logged in.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Post {
    // === Identification ===
    /// Post ID
    ///
    /// Read from and written to `id_string`. The API also sends a numeric
    /// `id`, which loses precision in consumers that parse numbers as doubles.
    #[serde(rename = "id_string")]
    pub id: PostId,
    /// Name of the blog that created this post
    pub blog_name: String,
    /// URL of the post
    pub post_url: String,
    /// Type of post
    ///
    /// Usually [`PostType::Blocks`], though some endpoints send the original
    /// type of older posts.
    #[serde(rename = "type")]
    pub post_type: PostType,
    /// Original post type before NPF conversion ("regular", "photo", etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_type: Option<String>,
    /// Blog UUID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tumblelog_uuid: Option<String>,
    /// Object type (usually "post")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_type: Option<String>,

    // === Timestamps ===
    /// Timestamp when the post was created (Unix time)
    pub timestamp: i64,
    /// Human-readable date string
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Scheduled publish time (Unix timestamp, for queued posts)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduled_publish_time: Option<i64>,
    /// Human-readable publish time (for queued posts)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publish_on: Option<String>,

    // === NPF Content ===
    /// Content blocks (NPF format)
    #[serde(default, deserialize_with = "crate::deserialize_content_blocks")]
    pub content: Vec<ContentBlock>,
    /// Layout blocks (NPF format)
    #[serde(default)]
    pub layout: Vec<LayoutBlock>,
    /// Reblog trail
    #[serde(default)]
    pub trail: Vec<TrailItem>,

    // === Metadata ===
    /// Post tags
    #[serde(default)]
    pub tags: Vec<String>,
    /// Short text summary
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Note count (reblogs + likes)
    #[serde(default)]
    pub note_count: u64,
    /// URL slug
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    /// Short URL (tmblr.co)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_url: Option<String>,
    /// Reblog key (needed for reblogging this post)
    #[serde(default)]
    pub reblog_key: String,
    /// Current state
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_response_state"
    )]
    pub state: Option<PostState>,
    /// Queued state
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queued_state: Option<String>,
    /// Whether this post uses NPF (blocks) format
    #[serde(default)]
    pub is_blocks_post_format: bool,
    /// Community Labels (mature-content advisory) applied to this post, if any.
    ///
    /// Typically `None`: Tumblr only returns this object to first-party clients,
    /// so third-party API credentials receive posts without it. See [`CommunityLabels`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_labels: Option<CommunityLabels>,

    // === Blog info ===
    /// Embedded blog information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<Blog>,

    // === Reblog chain ===
    /// ID of the parent post (direct reblog source)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_post_id: Option<PostId>,
    /// UUID of the parent blog
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_tumblelog_uuid: Option<String>,
    /// URL of the parent post
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_post_url: Option<String>,
    /// ID of the post this is reblogged from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblogged_from_id: Option<PostId>,
    /// URL of the post this is reblogged from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblogged_from_url: Option<String>,
    /// Name of the blog this was reblogged from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblogged_from_name: Option<String>,
    /// ID of the root post in the reblog chain
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblogged_root_id: Option<PostId>,
    /// URL of the root post in the reblog chain
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblogged_root_url: Option<String>,
    /// Name of the original poster
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reblogged_root_name: Option<String>,

    // === User relationship ===
    /// Whether the authenticated user follows this blog
    #[serde(skip_serializing_if = "Option::is_none")]
    pub followed: Option<bool>,
    /// Whether the authenticated user has liked this post
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liked: Option<bool>,

    // === Interaction permissions ===
    /// Whether the user can like this post
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_like: Option<bool>,
    /// Whether the user can reblog this post
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_reblog: Option<bool>,
    /// Whether the user can reply to this post
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_reply: Option<bool>,
    /// Whether the user can send this post in a message
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_send_in_message: Option<bool>,
    /// Whether the user can mute notifications for this post
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_mute: Option<bool>,
    /// Whether to display the blog's avatar
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_avatar: Option<bool>,
    /// URL of the content's source, if the post credits one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Reblog interactability setting
    #[serde(default)]
    pub interactability_reblog: String,

    // === Blaze/promotion ===
    /// Whether this post is currently blazed
    #[serde(default)]
    pub is_blazed: bool,
    /// Whether there's a pending blaze for this post
    #[serde(default)]
    pub is_blaze_pending: bool,
    /// Whether this post can be ignited (boosted)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_ignite: Option<bool>,
    /// Whether this post can be blazed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_blaze: Option<bool>,

    // === Mute state ===
    /// Whether notifications for this post are muted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    /// Timestamp when the mute ends (0 if not muted or muted indefinitely)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute_end_timestamp: Option<i64>,

    // === Submission info ===
    /// Author of the submission (only present for submission posts)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_author: Option<String>,
    /// Whether this is a submission post
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_submission: Option<bool>,
    /// Name of anonymous submitter
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anonymous_name: Option<String>,
    /// Email of anonymous submitter
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anonymous_email: Option<String>,
}

/// Tumblr Community Labels applied to a post — the mature-content advisory system
/// introduced in December 2022 (`mature` umbrella plus `sexual_themes`, `violence`,
/// and `drug_use` subcategories).
///
/// Undocumented in the public API reference. The object was observed live only in
/// Tumblr's first-party web frontend, where it is camelCased; the snake_case keys used
/// here are inferred from Tumblr's otherwise-uniform API naming. Tumblr returns this
/// object only to first-party clients, so posts fetched with third-party API credentials
/// arrive without it and [`Post::community_labels`] deserializes to `None`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CommunityLabels {
    /// Whether the post carries any community label. When `true` with an empty
    /// `categories`, the post is flagged under the generic `mature` label.
    #[serde(default)]
    pub has_community_label: bool,
    /// Advisory subcategories, e.g. `sexual_themes`, `violence`, `drug_use`. Kept as
    /// strings so categories Tumblr may add later cannot break deserialization.
    #[serde(default)]
    pub categories: Vec<String>,
    /// What applied the label: `author` (self-flagged) or `classifier` (automated).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_reporter: Option<String>,
}

/// Item in a reblog trail
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TrailItem {
    /// Content blocks in this trail item (NPF format)
    /// Note: Legacy posts may have this as a string; we skip those
    #[serde(default, deserialize_with = "crate::deserialize_content_blocks")]
    pub content: Vec<ContentBlock>,
    /// Raw HTML content (legacy format)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_raw: Option<String>,
    /// Layout blocks for this trail item
    #[serde(default)]
    pub layout: Vec<LayoutBlock>,
    /// Post information for this trail item
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post: Option<TrailPost>,
    /// Blog information for this trail item
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blog: Option<TrailBlog>,
    /// Whether this trail item is the root post
    ///
    /// Tumblr has only been seen to send this for posts in the legacy format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_root_item: Option<bool>,
}

/// Post reference in a trail item
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TrailPost {
    /// Post ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<PostId>,
}

/// Blog reference in a trail item
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TrailBlog {
    /// Blog name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Blog URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Blog UUID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
}

#[derive(Serialize, Default)]
struct BlocksQuery {
    limit: Option<u32>,
    offset: Option<u64>,
}

pub struct BlocksBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: BlocksQuery,
    next: NextPage,
}

impl BlocksBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: BlocksQuery::default(),
            next: NextPage::default(),
        }
    }

    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.offset = None;
        self.next = NextPage::from(link);
        self
    }

    pub async fn send(self) -> CrabResult<BlocksResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "blocks"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BlockedBlog {
    pub name: String,
    pub title: String,
    pub description: String,
    pub url: String,
    pub uuid: String,
    pub updated: i64,
    pub blocked_timestamp: i64,
    #[serde(default, deserialize_with = "crate::empty_object_as_none")]
    pub tumblrmart_accessories: Option<TumblrmartAccessories>,
    pub can_show_badges: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BlocksResponse {
    pub blocked_tumblelogs: Vec<BlockedBlog>,
    #[serde(rename = "_links", default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum BlockBlogRequest {
    Blog { blocked_tumblelog: String },
    Post { post_id: PostId },
}

#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct BlockBlogResponse {
    pub already_blocked: bool,
}

#[derive(Debug, Clone, Serialize)]
struct BulkBlockRequest {
    blocked_tumblelogs: String,
    force: bool,
}

pub struct FollowersBuilder {
    client: Crabrave,
    identifier: BlogIdentifier,
    query: FollowersQuery,
    next: NextPage,
}

#[derive(Serialize, Default)]
struct FollowersQuery {
    limit: Option<u32>,
    offset: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct FollowersResponse {
    pub total_users: u64,
    pub users: Vec<FollowerUser>,
    #[serde(rename = "_links", default)]
    pub links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct FollowerUser {
    pub name: String,
    pub url: String,
    pub following: bool,
    pub updated: i64,
}

impl FollowersBuilder {
    fn new(client: Crabrave, identifier: BlogIdentifier) -> Self {
        Self {
            client,
            identifier,
            query: FollowersQuery::default(),
            next: NextPage::default(),
        }
    }

    pub fn limit(mut self, limit: u32) -> Self {
        self.query.limit = Some(limit);
        self
    }

    pub fn offset(mut self, offset: u64) -> Self {
        self.query.offset = Some(offset);
        self
    }

    /// Continues from a previous response, given its `links.next`
    ///
    /// Call it on a builder set up like the one for the first page. The link
    /// replaces any position already set, such as an offset, and keeps the
    /// filters. [`send`](Self::send) returns [`CrabError::InvalidParameter`]
    /// if the link has no query parameters.
    pub fn next_page(mut self, link: &Link) -> Self {
        self.query.offset = None;
        self.next = NextPage::from(link);
        self
    }

    pub async fn send(self) -> CrabResult<FollowersResponse> {
        let path = api_path(&["blog", self.identifier.as_str(), "followers"])?;
        self.client.get_page(&path, &self.query, self.next).await
    }
}

/// Handler for operations on a specific blog post
///
/// Provides methods for fetching, editing, deleting, and muting an individual post.
/// Created by calling `crab.blogs("blog-name").post("post-id")`.
#[derive(Clone)]
pub struct BlogPost {
    client: Crabrave,
    blog: BlogIdentifier,
    id: PostId,
}

impl BlogPost {
    pub(crate) fn new(client: Crabrave, blog: BlogIdentifier, id: PostId) -> Self {
        Self { client, blog, id }
    }

    /// Fetches this post in NPF, converting legacy posts
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// # async fn example() -> Result<(), crabrave::CrabError> {
    /// # let crab = Crabrave::builder().consumer_key("key").build()?;
    /// let post = crab.blogs("staff").post("123456789").get().await?;
    /// println!("Post ID: {}", post.id);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get(self) -> CrabResult<Post> {
        let path = api_path(&["blog", self.blog.as_str(), "posts", self.id.as_str()])?;
        self.client.get_path(&path).await
    }

    /// Deletes this post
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
    /// crab.blogs("my-blog").post("123456").delete().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn delete(self) -> CrabResult<crate::handlers::posts::DeleteResponse> {
        let path = api_path(&["blog", self.blog.as_str(), "post", "delete"])?;
        self.client
            .post_json(&path, &serde_json::json!({ "id": self.id }))
            .await
    }

    /// Replaces this post
    ///
    /// Returns a builder that starts empty. Tumblr resets everything that you
    /// don't set: the tags are removed, and the post is **published**, even if
    /// it was a draft. To change part of a post, use
    /// [`Blogs::edit_from`](crate::Blogs::edit_from).
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::Crabrave;
    /// use crabrave::handlers::blog::PostState;
    /// use crabrave::npf::ContentBlock;
    ///
    /// # async fn example(crab: Crabrave) -> Result<(), crabrave::CrabError> {
    /// crab.blogs("my-blog")
    ///     .post("123456")
    ///     .replace()
    ///     .content([
    ///         ContentBlock::heading("New title"),
    ///         ContentBlock::text("New content!"),
    ///     ])
    ///     .tags(["new"])
    ///     .state(PostState::Draft)
    ///     .send()
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn replace(self) -> crate::handlers::posts::EditPostBuilder {
        crate::handlers::posts::EditPostBuilder::new(self.client, self.blog, self.id)
    }

    /// Mutes notifications for this post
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
    /// let response = crab.blogs("my-blog").post("123456").mute().await?;
    /// println!("Post muted: {}", response.muted);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mute(self) -> CrabResult<crate::handlers::posts::MuteResponse> {
        let path = api_path(&[
            "blog",
            self.blog.as_str(),
            "posts",
            self.id.as_str(),
            "mute",
        ])?;
        self.client.post_json(&path, &serde_json::json!({})).await
    }

    /// Mutes notifications for this post for a limited time
    ///
    /// # Arguments
    ///
    /// * `seconds` - How long to mute for, in seconds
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
    /// // Mute for an hour
    /// crab.blogs("my-blog").post("123456").mute_for(3600).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mute_for(self, seconds: u64) -> CrabResult<crate::handlers::posts::MuteResponse> {
        let path = api_path(&[
            "blog",
            self.blog.as_str(),
            "posts",
            self.id.as_str(),
            "mute",
        ])?;
        self.client
            .post_json(
                &path,
                &serde_json::json!({ "mute_length_seconds": seconds }),
            )
            .await
    }

    /// Unmutes notifications for this post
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
    /// crab.blogs("my-blog").post("123456").unmute().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn unmute(self) -> CrabResult<crate::handlers::posts::MuteResponse> {
        let path = api_path(&[
            "blog",
            self.blog.as_str(),
            "posts",
            self.id.as_str(),
            "mute",
        ])?;
        self.client.delete_path(&path).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_posts_builder_path_no_params() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let identifier = BlogIdentifier::from("staff");
        let builder = PostsBuilder::new(client, identifier);

        // We can't easily test the async send(), but we can verify the builder constructs correctly
        assert!(builder.query.limit.is_none());
        assert!(builder.query.offset.is_none());
    }

    #[test]
    fn test_posts_builder_with_params() {
        let client = Crabrave::builder()
            .consumer_key("test")
            .consumer_secret("test")
            .access_token("test")
            .build()
            .unwrap();
        let identifier = BlogIdentifier::from("staff");
        let builder = PostsBuilder::new(client, identifier)
            .limit(10)
            .offset(20)
            .post_type(PostType::Photo)
            .tag("art");

        assert_eq!(builder.query.limit, Some(10));
        assert_eq!(builder.query.offset, Some(20));
        assert_eq!(builder.query.post_type, Some(PostType::Photo));
        assert_eq!(builder.query.tag, Some(TagFilter::One("art".to_string())));
    }

    // The minimal set of non-defaulted `Post` fields; community labels are layered on top.
    const BASE_POST_FIELDS: &str = r#"
        "id_string": "820735101718626304",
        "blog_name": "rydengg",
        "post_url": "https://rydengg.tumblr.com/post/820735101718626304",
        "type": "blocks",
        "timestamp": 1782713987
    "#;

    #[test]
    fn test_post_deserializes_community_labels_with_categories() {
        let json = format!(
            r#"{{ {BASE_POST_FIELDS}, "community_labels": {{
                "has_community_label": true,
                "categories": ["sexual_themes", "drug_use"],
                "last_reporter": "author"
            }} }}"#
        );
        let post: Post = serde_json::from_str(&json).unwrap();
        let labels = post
            .community_labels
            .expect("labeled post should carry community_labels");
        assert!(labels.has_community_label);
        assert_eq!(labels.categories, ["sexual_themes", "drug_use"]);
        assert_eq!(labels.last_reporter.as_deref(), Some("author"));
    }

    #[test]
    fn test_post_deserializes_mature_umbrella_label() {
        // The shape observed on live posts: flagged mature with no explicit subcategory.
        let json = format!(
            r#"{{ {BASE_POST_FIELDS}, "community_labels": {{
                "has_community_label": true,
                "categories": [],
                "last_reporter": "classifier"
            }} }}"#
        );
        let post: Post = serde_json::from_str(&json).unwrap();
        let labels = post.community_labels.unwrap();
        assert!(labels.has_community_label);
        assert!(labels.categories.is_empty());
    }

    #[test]
    fn test_post_without_community_labels_is_none() {
        // Regression guard: the field is absent from third-party API responses, so
        // `#[serde(default)]` must yield `None` rather than fail to deserialize.
        let json = format!(r#"{{ {BASE_POST_FIELDS} }}"#);
        let post: Post = serde_json::from_str(&json).unwrap();
        assert!(post.community_labels.is_none());
    }

    #[test]
    fn test_post_without_labels_omits_field_when_serialized() {
        // `skip_serializing_if` keeps the envelope clean for the common unlabeled case.
        let json = format!(r#"{{ {BASE_POST_FIELDS} }}"#);
        let post: Post = serde_json::from_str(&json).unwrap();
        let out = serde_json::to_string(&post).unwrap();
        assert!(!out.contains("community_labels"));
    }

    #[test]
    fn notification_type_uses_live_mention_strings() {
        // Tumblr's live activity feed emits `user_mention` / `note_mention` for mentions;
        // the `mention_in_*` strings were not observed on any notification (2026-07-01).
        assert_eq!(NotificationType::UserMention.as_str(), "user_mention");
        assert_eq!(NotificationType::NoteMention.as_str(), "note_mention");

        assert_eq!(
            serde_json::from_str::<NotificationType>(r#""user_mention""#).unwrap(),
            NotificationType::UserMention
        );
        assert_eq!(
            serde_json::from_str::<NotificationType>(r#""note_mention""#).unwrap(),
            NotificationType::NoteMention
        );
    }

    #[test]
    fn notification_type_as_str_matches_serde_for_all_variants() {
        // `as_str` (used to build the `types` query) and the serde representation must
        // agree, or a filter built from the enum would disagree with a deserialized value.
        use NotificationType::*;
        let all = [
            Like,
            Reply,
            Follow,
            UserMention,
            NoteMention,
            MentionInPost,
            MentionInReply,
            ReblogNaked,
            ReblogWithContent,
            Ask,
            AnsweredAsk,
            NewGroupBlogMember,
            PostAttribution,
            PostFlagged,
            PostAppealAccepted,
            PostAppealRejected,
            WhatYouMissed,
            ConversationalNote,
        ];
        for t in all {
            let json = serde_json::to_string(&t).unwrap();
            let serde_str = json.trim_matches('"');
            assert_eq!(t.as_str(), serde_str, "as_str and serde disagree for {t:?}");
        }
    }
}
