use rt::prelude::*;

#[loader]
async fn load(slug: §Option<String>, db: Db) -> Result<String> {
    db.post_title(slug.as_deref().unwrap_or("home")).await
}

#[page]
fn page(title: String) -> View {
    view! {
        <h1>{&title}</h1>
    }
}
