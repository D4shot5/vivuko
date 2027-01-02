use rt::prelude::*;

#[loader]
async fn load(slug: String, db: Db) -> Result<String> {
    db.post_title(&slug).await
}

#[page]
fn page(title: String) -> View {
    view! {
        <h1>{&title}</h1>
    }
}
