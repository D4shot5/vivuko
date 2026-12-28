use rt::prelude::*;

#[loader]
async fn load(session: §Session) -> Result<u32> {
    Ok(session.visits)
}

#[page]
fn page(visits: u32) -> View {
    view! {
        <p>"Visits: " {visits}</p>
    }
}
