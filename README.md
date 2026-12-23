# crabrave

An ergonomic Rust client for the Tumblr API, inspired by [Octocrab](https://github.com/XAMPPRocky/octocrab).

## Features

- OAuth2 authentication
- Type-safe builder patterns for all API operations
- NPF (Neue Post Format) support for modern posts
    - Note that this project supports NPF _only_. Legacy posts will be returned in the trail content of `Post` structs
- Media uploads 
- Runtime-agnostic async
- Comprehensive error handling with rate limit detection

## Installation

```toml
[dependencies]
crabrave = "2.0.0"
```

## Quick Start

```rust,no_run
use crabrave::Crabrave;

#[tokio::main]
async fn main() -> Result<(), crabrave::CrabError> {
    let crab = Crabrave::builder()
        .consumer_key("your_consumer_key")
        .consumer_secret("your_consumer_secret")
        .access_token("your_access_token")
        .build()?;

    // Get blog info
    let info = crab.blogs("staff").info().await?;
    println!("Blog: {}", info.blog.title);

    // Get dashboard posts
    let dashboard = crab.users().dashboard().limit(20).send().await?;
    for post in dashboard.posts {
        println!("{}: {}", post.blog_name, post.id);
    }

    Ok(())
}
```

## OAuth2 Flow

```rust,no_run
use crabrave::Crabrave;
use crabrave::oauth::{OAuth2Config, OAuthScope};

async fn authenticate() -> Result<Crabrave, crabrave::CrabError> {
    // 1. Generate authorization URL
    let config = OAuth2Config::new(
        "consumer_key",
        "consumer_secret",
        "http://localhost:8080/callback",
        vec![OAuthScope::Basic],
    )?;
    let (auth_url, csrf_token) = config.authorize_url();

    // 2. Direct user to auth_url, receive code in callback

    // 3. Exchange code for token
    let token = config.exchange_code("authorization_code").await?;

    // 4. Use token with client
    Crabrave::builder()
        .consumer_key("consumer_key")
        .consumer_secret("consumer_secret")
        .access_token(&token.access_token)
        .build()
}
```

## Creating Posts

```rust,no_run
use crabrave::Crabrave;
use crabrave::media::MediaSource;
use crabrave::npf::ContentBlock;

async fn create_posts(crab: &Crabrave) -> Result<(), crabrave::CrabError> {
    // Text post
    crab.blogs("my-blog")
        .create_post()
        .add_block(ContentBlock::text("Hello from Rust!"))
        .tags(vec!["rust", "crabrave"])
        .send()
        .await?;

    // Post with image upload
    crab.blogs("my-blog")
        .create_post()
        .add_image(MediaSource::from_path("/path/to/image.jpg")?)
        .send()
        .await?;

    Ok(())
}
```

## Pagination

List responses carry a link to the next page. Pass it to `next_page()` on a builder set up like the first one:

```rust,no_run
# async fn example(crab: crabrave::Crabrave) -> Result<(), crabrave::CrabError> {
let posts = || crab.blogs("staff").posts().tag("art").limit(20);

let mut page = posts().send().await?;
loop {
    for post in &page.posts {
        println!("{:?}", post.post_url);
    }
    let Some(next) = page.links.and_then(|links| links.next) else {
        break;
    };
    page = posts().next_page(&next).send().await?;
}
# Ok(())
# }
```

Tagged posts and community members have no such link. Use `before()` and `page()` there.

## Unsupported Endpoints

If Tumblr adds an endpoint that crabrave doesn't cover yet, call it with `get`, `post`, `put`, `patch` or `delete`. These add your credentials, handle rate limits and errors, and deserialize the response into your own type.

```rust,no_run
#[derive(serde::Deserialize)]
struct Widget {
    name: String,
}

async fn widgets(crab: crabrave::Crabrave) -> Result<(), crabrave::CrabError> {
    let widget: Widget = crab.get("blog/staff/widget", Some(&[("limit", 20)])).await?;

    let body = serde_json::json!({ "name": "sprocket" });
    let created: Widget = crab.post("blog/staff/widget", Some(&body)).await?;

    Ok(())
}
```

## Error Handling

```rust,no_run
use crabrave::{CrabError, Crabrave};

async fn print_blog_name(crab: &Crabrave) {
    match crab.blogs("nonexistent").info().await {
        Ok(info) => println!("{}", info.blog.name),
        Err(CrabError::RateLimit { retry_after, .. }) => {
            println!("Rate limited, retry after {:?}s", retry_after);
        }
        Err(e) if e.status() == Some(404) => println!("No such blog"),
        Err(CrabError::Api { status, message, .. }) => {
            println!("API error {}: {}", status, message);
        }
        Err(e) => println!("Error: {}", e),
    }
}
```

When refreshing an access token, `CrabError::OAuth` means that Tumblr rejected the request, and its code is `invalid_grant` if the user has to log in again. A lost connection or an outage is a different error, so you can try again later:

```rust,no_run
use crabrave::{CrabError, oauth::OAuth2Config};

async fn refresh(config: &OAuth2Config, refresh_token: &str) {
    match config.refresh_access_token(refresh_token).await {
        Ok(token) => println!("Token expires in {:?}s", token.expires_in),
        Err(CrabError::OAuth { error, .. }) if error == "invalid_grant" => {
            println!("Please log in again");
        }
        Err(e) => println!("Could not refresh, try again later: {}", e),
    }
}
```

## API Coverage

| Module | Endpoints |
|--------|-----------|
| Blogs | info, posts, avatar, followers, following, likes, blocks, drafts, queue, submissions, notifications, notes, pages |
| Users | info, dashboard, likes, following, follow/unfollow, like/unlike, filtered tags, filtered content |
| Posts | get, create, edit, delete, reblog, mute |
| Tagged | search posts by tag |
| Communities | info, timeline, join/leave, members, invitations, moderation, reactions |
