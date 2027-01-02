use vivuko::prelude::*;

use crate::domain::post::Post;

#[loader]
async fn load(db: Db) -> Result<Vec<Post>> {
    db.posts().newest().await
}

#[page]
fn page(posts: Vec<Post>) -> View {
    view! {
        <h1>"Posts"</h1>
        <ul>
            @for post in posts {
                <li>
                    <a href=routes::posts::by_id(post.id)>{&post.title}</a>
                    <p>{&post.summary}</p>
                </li>
            }
        </ul>
        <a href=routes::posts::new()>"New post"</a>
    }
}
