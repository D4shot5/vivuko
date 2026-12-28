use vivuko::prelude::*;

use crate::domain::post::{DeletePost, LikePost, Post, PostId};

#[loader]
async fn load(id: PostId, db: Db) -> Result<Post> {
    db.posts().find(id).await?.ok_or_else(vivuko::not_found)
}

/// Like a post. Returns new like count.
#[server]
#[tool(scope = "posts:write")]
async fn like(id: PostId, user: Auth, db: Db) -> Result<i32> {
    let can = user.can::<LikePost>(id)?;
    db.posts().like(can).await
}

/// Delete a post.
#[server]
#[effect(destructive)]
async fn delete(id: PostId, user: Auth, db: Db) -> Result<Redirect> {
    let post = db.posts().find(id).await?.ok_or_else(vivuko::not_found)?;
    let can = user.can::<DeletePost>(&post)?;
    db.posts().delete(can).await?;
    Ok(vivuko::redirect(routes::posts::index()))
}

#[page]
fn page(post: Post) -> View {
    view! {
        <h1>{&post.title}</h1>
        <p>{&post.summary}</p>
        <p>"Likes: " {post.likes}</p>
        <a href=routes::posts::index()>"All posts"</a>
    }
}
