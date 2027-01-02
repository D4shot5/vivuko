use rt::prelude::*;

#[loader]
async fn load(db: Db) -> Result<u32> {
    db.visits().await
}

#[page]
fn page(§visits: String) -> View {
    view! {
        <p>"Visits: " {&visits}</p>
    }
}
