use rt::prelude::*;

#[loader]
async fn load(§id: String) -> Result<String> {
    Ok(id)
}

#[page]
fn page(id: String) -> View {
    view! {
        <h1>{&id}</h1>
    }
}
